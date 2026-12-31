//! Artoo putting a newer Artoo in its own place: the release's file for this system and its signature downloaded, the
//! signature checked with the key this build carries (`update-key.pub`; the other half signs in the release workflow),
//! the new one readied beside this one, and at Restart — or as Artoo quits — swapped with it. What stands in the place
//! (`Place`) is macOS's bundle, Linux's AppImage or the folder a Windows zip or a Linux archive was unpacked to. What
//! Artoo downloads itself has no mark of a browser's download, so the system opens it as it opened this one. Where it
//! cannot be replaced (a build run in place, a disk image, a folder of another user's, a system's package) the card
//! offers the download page as before.

use crate::Release;
use artoo_core::{applog, http, platform};
use gpui::App;
use semver::Version;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// The key a release's zip is signed for; `install.sh` holds the same one.
const KEY: &str = include_str!("../update-key.pub");
/// The most a release's zip may weigh.
const MOST: u64 = 1 << 30;
const BUNDLE_ID: &str = "io.github.thernal.artoo";

/// A release's file for this place: where it and its signature are.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Build {
    pub name: String,
    pub file: String,
    pub signature: String,
    pub size: u64,
}

/// How far the update is; one for the app, whichever window asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum State {
    #[default]
    Idle,
    /// On its way, `size` bytes in all.
    Getting {
        version: Version,
        size: u64,
    },
    /// Checked and unpacked: Restart puts `new` in this one's place.
    Ready {
        version: Version,
        new: PathBuf,
    },
    Failed {
        version: Version,
        why: String,
    },
}

static STATE: Mutex<State> = Mutex::new(State::Idle);

/// Where the update of `version` is; `Idle` for another version's.
pub(crate) fn state(of: &Version) -> State {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match &state {
        State::Getting { version, .. }
        | State::Ready { version, .. }
        | State::Failed { version, .. }
            if version == of =>
        {
            state
        }
        _ => State::Idle,
    }
}

fn set(state: State) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = state;
}

/// A state for a picture of the card.
pub(crate) fn sample(state: State) {
    set(state);
}

/// How much of the download is here, 0 to 1.
pub(crate) fn share(version: &Version, size: u64) -> f32 {
    // A picture's download is always as far.
    if std::env::var_os("ARTOO_SNAPSHOT").is_some() {
        return 0.42;
    }
    folder(version).map_or(0., |dir| share_in(&dir, size))
}

fn share_in(dir: &Path, size: u64) -> f32 {
    // On its way it is beside its name, `.dl` added (`http::send`'s output).
    let file = file_in(dir);
    let here = std::fs::metadata(file.with_extension("file.dl"))
        .or_else(|_| std::fs::metadata(&file))
        .map_or(0, |m| m.len());
    if size == 0 {
        return 0.;
    }
    (here as f64 / size as f64).clamp(0., 1.) as f32
}

/// Whether Artoo can put `release` in its own place.
pub(crate) fn can(release: &Release) -> bool {
    release.build.is_some()
}

/// What an update replaces.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    /// macOS's `Artoo.app`.
    Bundle(PathBuf),
    /// Linux's one file.
    AppImage(PathBuf),
    /// The folder a Windows zip or a Linux archive was unpacked to, and the program in it. The folder may hold files of
    /// the user's too: only the package's own are replaced.
    Folder(PathBuf, PathBuf),
}

/// The program in a package's folder.
const PROGRAM: &str = if cfg!(windows) { "Artoo.exe" } else { "artoo" };

impl Place {
    /// The release's file that goes here (the release workflow's names).
    fn file(&self, version: &Version) -> String {
        match self {
            Place::Bundle(_) => format!("Artoo-{version}-macos.zip"),
            Place::AppImage(_) => format!("Artoo-{version}-x86_64.AppImage"),
            Place::Folder(..) if cfg!(windows) => format!("Artoo-{version}-windows-x64.zip"),
            Place::Folder(..) => format!("artoo-{version}-linux-x86_64.tar.gz"),
        }
    }

    /// What the signature of `name` is of. The bundle says its version itself, so its is the file's alone, as
    /// `install.sh` and Artoo 2.7 check it; the others have the name after the file, so that an older one is not taken
    /// under a newer name.
    fn signed(&self, mut file: Vec<u8>, name: &str) -> Vec<u8> {
        if !matches!(self, Place::Bundle(_)) {
            file.push(b'\n');
            file.extend_from_slice(name.as_bytes());
        }
        file
    }

    /// The folder the swap is made in.
    fn dir(&self) -> Option<&Path> {
        match self {
            Place::Bundle(path) | Place::AppImage(path) => path.parent(),
            Place::Folder(dir, _) => Some(dir),
        }
    }

    /// What starts Artoo again.
    fn starts(&self) -> &Path {
        match self {
            Place::Bundle(path) | Place::AppImage(path) | Place::Folder(_, path) => path,
        }
    }
}

/// The name of `version`'s file for this Artoo, when it can be replaced.
pub(crate) fn file_of(version: &Version) -> Option<String> {
    // A picture is macOS's.
    if std::env::var_os("ARTOO_SNAPSHOT").is_some() {
        return Some(Place::Bundle(PathBuf::new()).file(version));
    }
    Some(here()?.file(version))
}

/// Where this process runs from, when it can be replaced. Looked for once, before anything is moved: after a swap Linux
/// says the old program's new place.
fn here() -> Option<&'static Place> {
    static HERE: OnceLock<Option<Place>> = OnceLock::new();
    HERE.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let place = if cfg!(target_os = "macos") {
            Place::Bundle(bundle_of(&exe)?)
        } else if !cfg!(target_arch = "x86_64") {
            return None;
        } else {
            let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
            match image_of(&exe, var("APPIMAGE"), var("APPDIR")) {
                Some(image) => Place::AppImage(image),
                None => Place::Folder(folder_of(&exe)?, exe),
            }
        };
        writable(place.dir()?).then_some(place)
    })
    .as_ref()
}

/// The bundle `exe` is the app of. One macOS runs from a hidden read-only copy (opened where it was downloaded) is none.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let app = exe.parent()?.parent()?.parent()?;
    let bundled =
        app.extension().is_some_and(|x| x == "app") && exe.starts_with(app.join("Contents/MacOS"));
    let moved = app
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation");
    (bundled && !moved).then(|| app.to_owned())
}

/// The AppImage `exe` runs from. The two variables are its runtime's, and a program started from another AppImage has
/// that one's: `exe` is then not in its folder.
fn image_of(exe: &Path, image: Option<PathBuf>, mounted: Option<PathBuf>) -> Option<PathBuf> {
    let (image, mounted) = (image?, mounted?);
    (exe.starts_with(mounted) && image.is_absolute() && image.is_file()).then_some(image)
}

/// The folder of a package `exe` is in: the plugins' library and the licences beside it say it is one, not a build's.
fn folder_of(exe: &Path) -> Option<PathBuf> {
    use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
    let dir = exe.parent()?;
    let named = exe.file_name()?.eq_ignore_ascii_case(PROGRAM);
    let library = dir.join(format!("{DLL_PREFIX}artoo_plugin_sdk{DLL_SUFFIX}"));
    let licences = dir.join("licenses/intellij-icons-NOTICE");
    (named && library.is_file() && licences.is_file()).then(|| dir.to_owned())
}

/// Whether a file can be made in `dir` (its permissions do not say it all: a disk image is read-only).
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".artoo-{}", std::process::id()));
    let made = std::fs::create_dir(&probe).is_ok();
    let _ = std::fs::remove_dir(&probe);
    made
}

fn root() -> Option<PathBuf> {
    Some(platform::data_dir()?.join("update"))
}

fn folder(version: &Version) -> Option<PathBuf> {
    Some(root()?.join(version.to_string()))
}

fn file_in(dir: &Path) -> PathBuf {
    dir.join("update.file")
}

/// Called once as the app starts: clears what the last update left, and puts a ready one in place as Artoo quits.
pub(crate) fn install(cx: &mut App) {
    if std::env::var_os("ARTOO_SNAPSHOT").is_some() {
        return;
    }
    here();
    cx.background_executor()
        .spawn(async {
            if let Some(root) = root() {
                let _ = std::fs::remove_dir_all(root);
            }
            if let Some(place) = here() {
                clear(place);
            }
        })
        .detach();
    cx.on_app_quit(|_| {
        if let Err(why) = put_in_place() {
            applog::line(&format!("update: not put in place: {why}"));
        }
        async {}
    })
    .detach();
}

/// What an earlier update left beside `place`. An old program still in use (an agent's `Artoo mcp`) stays on Windows
/// until a later start.
fn clear(place: &Place) {
    match place {
        Place::Bundle(app) => {
            let _ = std::fs::remove_dir_all(app.with_file_name(OLD));
            let _ = std::fs::remove_dir_all(app.with_file_name(NEW));
        }
        Place::AppImage(image) => {
            if let Some(new) = new_image(image) {
                let _ = std::fs::remove_file(new);
            }
        }
        Place::Folder(dir, _) => {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name == NEW_FILES || name.starts_with(OLD_FILES) {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }
    }
}

/// Downloads `release` and readies it, unless one is on its way. The windows are drawn as it goes.
pub(crate) fn start(release: &Release, cx: &mut App) {
    let Some(build) = release.build.clone() else {
        return;
    };
    {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*state, State::Getting { .. }) {
            return;
        }
        *state = State::Getting {
            version: release.version.clone(),
            size: build.size,
        };
    }
    cx.refresh_windows();
    let version = release.version.clone();
    cx.spawn(async move |cx| {
        let of = version.clone();
        let mut got = cx.background_executor().spawn(async move {
            let dir = folder(&of).ok_or("Artoo has no data folder here")?;
            let place = here().ok_or(NOT_HERE)?;
            get(&build, &of, &dir, place)
        });
        let result = loop {
            let tick = cx.background_executor().timer(Duration::from_millis(250));
            match race(&mut got, tick).await {
                Some(result) => break result,
                None => cx.update(|cx| cx.refresh_windows()),
            }
        };
        set(match result {
            Ok(new) => State::Ready { version, new },
            Err(why) => {
                applog::line(&format!("update {version}: {why}"));
                State::Failed { version, why }
            }
        });
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

/// `work`'s answer, or none when `tick` came first.
async fn race<T>(
    work: &mut (impl Future<Output = T> + Unpin),
    tick: impl Future<Output = ()>,
) -> Option<T> {
    let mut tick = std::pin::pin!(tick);
    std::future::poll_fn(|cx| {
        if let std::task::Poll::Ready(done) = std::pin::Pin::new(&mut *work).poll(cx) {
            return std::task::Poll::Ready(Some(done));
        }
        tick.as_mut().poll(cx).map(|()| None)
    })
    .await
}

/// Puts the update that is ready in place and starts it. `Err` leaves this Artoo as it is.
pub(crate) fn restart(cx: &mut App) {
    let ready = STATE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let State::Ready { version, .. } = ready else {
        return;
    };
    match put_in_place() {
        Ok(()) => {
            // macOS opens the bundle it finds by itself.
            if let Some(place) = here().filter(|p| !matches!(p, Place::Bundle(_))) {
                cx.set_restart_path(place.starts().to_owned());
            }
            cx.restart();
        }
        Err(why) => {
            applog::line(&format!("update {version}: not put in place: {why}"));
            set(State::Failed { version, why });
            cx.refresh_windows();
        }
    }
}

/// Swaps the ready one with this one, once.
fn put_in_place() -> Result<(), String> {
    let State::Ready { new, .. } =
        std::mem::take(&mut *STATE.lock().unwrap_or_else(|e| e.into_inner()))
    else {
        return Ok(());
    };
    let place = here().ok_or(NOT_HERE)?;
    let put = match place {
        Place::Bundle(app) => swap(&new, app, &new.with_file_name(OLD)),
        // The running one is read on from the file it was mounted from, though its name is another's now.
        Place::AppImage(image) => std::fs::rename(&new, image),
        Place::Folder(dir, _) => {
            let aside = dir.join(format!("{OLD_FILES}{}", platform::uid()));
            replace(&new, dir, &aside)
        }
    };
    put.map_err(|e| match e.kind() {
        ErrorKind::PermissionDenied if cfg!(target_os = "macos") => {
            "macOS did not let Artoo replace itself. Allow Artoo in System Settings → Privacy & Security → App \
             Management, then try again"
                .to_owned()
        }
        _ => format!("it could not be put in place of {}: {e}", place.starts().display()),
    })
}

const NOT_HERE: &str = "this Artoo cannot be replaced where it is";
/// In a package's folder: the new files until the swap, the old ones after it.
const NEW_FILES: &str = ".artoo-new";
const OLD_FILES: &str = ".artoo-old-";
const OLD: &str = ".Artoo-old.app";
const NEW: &str = ".Artoo-new.app";

/// `app` moved to `aside` and `new` to its place; `app` is back when that fails. The old one stays until the next start,
/// as this process still runs from it. On another volume than `new` both wait beside `app`.
fn swap(new: &Path, app: &Path, aside: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(aside);
    match std::fs::rename(app, aside) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {
            let near = app.with_file_name(NEW);
            let _ = std::fs::remove_dir_all(&near);
            run(Command::new("/usr/bin/ditto").arg(new).arg(&near))
                .map_err(std::io::Error::other)?;
            return swap(&near, app, &app.with_file_name(OLD));
        }
        Err(e) => return Err(e),
    }
    std::fs::rename(new, app).inspect_err(|_| {
        let _ = std::fs::rename(aside, app);
    })
}

/// Every file of `new` put in `dir`, the one there under its name moved to `aside`; all are back when one fails.
/// Windows lets a program and a library in use be moved, never written over or deleted.
fn replace(new: &Path, dir: &Path, aside: &Path) -> std::io::Result<()> {
    let files = files_in(new)?;
    if files.is_empty() {
        return Err(std::io::Error::other("the new files are gone"));
    }
    // Each file put, and whether one was there before.
    let mut put: Vec<(&PathBuf, bool)> = Vec::new();
    let mut failed = None;
    for file in &files {
        let (to, old) = (dir.join(file), aside.join(file));
        let there = to.exists();
        let done = (|| {
            for path in [&to, &old] {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            if there {
                std::fs::rename(&to, &old)?;
            }
            std::fs::rename(new.join(file), &to).inspect_err(|_| {
                if there {
                    let _ = std::fs::rename(&old, &to);
                }
            })
        })();
        match done {
            Ok(()) => put.push((file, there)),
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
    }
    let Some(e) = failed else {
        return Ok(());
    };
    for (file, there) in put.into_iter().rev() {
        let to = dir.join(file);
        let _ = std::fs::rename(&to, new.join(file));
        if there {
            let _ = std::fs::rename(aside.join(file), &to);
        }
    }
    Err(e)
}

/// The files under `dir`, by their paths in it.
fn files_in(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(dir.join(&folder))? {
            let entry = entry?;
            let path = folder.join(entry.file_name());
            match entry.file_type()?.is_dir() {
                true => folders.push(path),
                false => files.push(path),
            }
        }
    }
    files.sort();
    Ok(files)
}

/// What `version` puts in `place`, out of its file in `dir`, once the file's signature holds.
fn get(build: &Build, version: &Version, dir: &Path, place: &Place) -> Result<PathBuf, String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = file_in(dir);
    let signature = dir.join("update.sig");
    // The signature first: a release without one costs no download.
    download(&build.signature, &signature, 4096, 60)?;
    download(&build.file, &file, MOST, 30 * 60)?;
    let read = |path: &Path| std::fs::read(path).map_err(|e| e.to_string());
    signed(
        &place.signed(read(&file)?, &build.name),
        &read(&signature)?,
        &point_of(KEY),
    )?;
    let new = ready(place, &file, version, dir)?;
    let _ = std::fs::remove_file(&file);
    Ok(new)
}

/// The checked `file` made into what is swapped with `place`, on the same volume but for the bundle's.
fn ready(place: &Place, file: &Path, version: &Version, dir: &Path) -> Result<PathBuf, String> {
    let unpacked = |e: String| format!("it could not be unpacked: {e}");
    match place {
        Place::Bundle(_) => {
            let into = dir.join("new");
            run(Command::new("/usr/bin/ditto")
                .args(["-x", "-k"])
                .arg(file)
                .arg(&into))
            .map_err(unpacked)?;
            let app = into.join("Artoo.app");
            is_artoo(&app, version)?;
            Ok(app)
        }
        Place::AppImage(image) => {
            let new = new_image(image).ok_or(NOT_HERE)?;
            std::fs::copy(file, &new).map_err(|e| e.to_string())?;
            runs(&new).map_err(|e| e.to_string())?;
            Ok(new)
        }
        Place::Folder(to, _) => {
            let into = dir.join("new");
            unpack(file, &into).map_err(unpacked)?;
            // One folder is in it, the package.
            let package = (std::fs::read_dir(&into).map_err(|e| e.to_string())?)
                .flatten()
                .map(|e| e.path())
                .find(|p| p.join(PROGRAM).is_file())
                .ok_or("there is no Artoo in it")?;
            let new = to.join(NEW_FILES);
            let _ = std::fs::remove_dir_all(&new);
            copy(&package, &new).map_err(|e| e.to_string())?;
            Ok(new)
        }
    }
}

/// Where an AppImage's next one waits: beside it, by a name of its own.
fn new_image(image: &Path) -> Option<PathBuf> {
    let name = image.file_name()?.to_string_lossy().into_owned();
    Some(image.with_file_name(format!(".{name}.new")))
}

/// Lets `file` be run.
fn runs(file: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))?;
    }
    let _ = file;
    Ok(())
}

/// A package into `into`: Windows's is a zip, Linux's a tar with each file's mode.
fn unpack(file: &Path, into: &Path) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    if cfg!(windows) {
        let file = std::fs::File::open(file).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        return zip.extract(into).map_err(|e| e.to_string());
    }
    run(Command::new("tar")
        .arg("-xzf")
        .arg(file)
        .arg("-C")
        .arg(into))
    .map(|_| ())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    for file in files_in(from)? {
        let out = to.join(&file);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from.join(&file), out)?;
    }
    Ok(())
}

fn download(url: &str, to: &Path, most: u64, seconds: u64) -> Result<(), String> {
    let request = http::Request::get(url)
        .output(to.to_owned())
        .follow()
        .max_filesize(most)
        .timeout(seconds);
    match http::send(&request) {
        Ok(answer) if answer.ok() => Ok(()),
        Ok(answer) => Err(format!(
            "the download failed: GitHub answered {}",
            answer.status
        )),
        Err(e) => Err(format!("the download failed: {e}")),
    }
}

/// Whether `signature` is `message`'s by the other half of `point`.
fn signed(message: &[u8], signature: &[u8], point: &[u8]) -> Result<(), String> {
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, point)
        .verify(message, signature)
        .map_err(|_| "its signature is not Artoo's, so it was not installed".to_owned())
}

/// A P-256 key's point: the last 65 bytes of what its PEM holds.
fn point_of(pem: &str) -> Vec<u8> {
    use base64::Engine;
    let text: String = (pem.lines().map(str::trim))
        .filter(|l| !l.starts_with("-----"))
        .collect();
    let der = (base64::engine::general_purpose::STANDARD.decode(text)).unwrap_or_default();
    der[der.len().saturating_sub(65)..].to_vec()
}

/// A signed zip is Artoo's, but maybe an older one put under a newer name: the bundle says which it is.
fn is_artoo(app: &Path, version: &Version) -> Result<(), String> {
    let says = |key: &str| {
        run(Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw", "-o", "-"])
            .arg(app.join("Contents/Info.plist")))
        .unwrap_or_default()
    };
    let (id, its) = (
        says("CFBundleIdentifier"),
        says("CFBundleShortVersionString"),
    );
    if id != BUNDLE_ID || its != version.to_string() {
        return Err(format!(
            "the file is not Artoo {version}, so it was not installed"
        ));
    }
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app))
    .map(|_| ())
    .map_err(|_| "the app in it is damaged".to_owned())
}

/// What `command` printed; its words when it failed.
fn run(command: &mut Command) -> Result<String, String> {
    let out = command.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_app_in_its_own_bundle_can_be_replaced() {
        let app = |p: &str| bundle_of(Path::new(p));
        assert_eq!(
            app("/Applications/Artoo.app/Contents/MacOS/Artoo"),
            Some("/Applications/Artoo.app".into())
        );
        assert_eq!(app("/src/target/debug/artoo"), None);
        assert_eq!(
            app("/private/var/folders/x/AppTranslocation/1-2/d/Artoo.app/Contents/MacOS/Artoo"),
            None
        );
    }

    #[test]
    fn the_installer_checks_with_the_same_key() {
        let script = include_str!("../../../install.sh").replace("\r\n", "\n");
        assert!(script.contains(KEY.replace("\r\n", "\n").trim()));
    }

    #[test]
    fn an_app_that_cannot_be_put_in_place_leaves_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let (app, new, aside) = (
            dir.path().join("A.app"),
            dir.path().join("n"),
            dir.path().join("o"),
        );
        std::fs::create_dir(&app).unwrap();
        std::fs::write(app.join("v"), "old").unwrap();
        assert!(swap(&new, &app, &aside).is_err());
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "old");
        std::fs::create_dir(&new).unwrap();
        std::fs::write(new.join("v"), "new").unwrap();
        swap(&new, &app, &aside).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(aside.join("v")).unwrap(), "old");
    }

    /// Half sent by a host that waits: half is said, all once it came.
    #[test]
    fn the_download_says_how_far_it_is() {
        use std::io::{Read, Write};
        let dir = tempfile::tempdir().unwrap();
        let host = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.zip", host.local_addr().unwrap());
        let (go_on, wait) = std::sync::mpsc::channel();
        let sends = std::thread::spawn(move || {
            let (mut to, _) = host.accept().unwrap();
            let _ = to.read(&mut [0; 4096]);
            to.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 200000\r\nConnection: close\r\n\r\n")
                .unwrap();
            to.write_all(&[7; 100_000]).unwrap();
            let _ = wait.recv();
            to.write_all(&[7; 100_000]).unwrap();
        });
        let zip = file_in(dir.path());
        let gets = std::thread::spawn(move || download(&url, &zip, MOST, 20));
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while share_in(dir.path(), 200_000) < 0.5 && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(share_in(dir.path(), 200_000), 0.5);
        go_on.send(()).unwrap();
        gets.join().unwrap().unwrap();
        sends.join().unwrap();
        assert_eq!(share_in(dir.path(), 200_000), 1.);
    }

    /// A key of the test's own, and what it signs.
    fn signer() -> (Vec<u8>, impl Fn(&[u8]) -> Vec<u8>) {
        use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING as KIND, EcdsaKeyPair, KeyPair};
        let random = ring::rand::SystemRandom::new();
        let made = EcdsaKeyPair::generate_pkcs8(&KIND, &random).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&KIND, made.as_ref(), &random).unwrap();
        let point = pair.public_key().as_ref().to_vec();
        (point, move |message: &[u8]| {
            pair.sign(&random, message).unwrap().as_ref().to_vec()
        })
    }

    #[test]
    fn a_file_is_taken_only_as_it_was_signed_and_only_under_its_name() {
        let (point, sign) = signer();
        let image = Place::AppImage(PathBuf::new());
        let of = |file: &[u8], name: &str| image.signed(file.to_vec(), name);
        let signature = sign(&of(b"bytes", "Artoo-9.0.0"));
        signed(&of(b"bytes", "Artoo-9.0.0"), &signature, &point).unwrap();
        assert!(signed(&of(b"bytez", "Artoo-9.0.0"), &signature, &point).is_err());
        assert!(signed(&of(b"bytes", "Artoo-9.0.1"), &signature, &point).is_err());
        // Another key's: the one this build carries.
        assert!(signed(&of(b"bytes", "Artoo-9.0.0"), &signature, &point_of(KEY)).is_err());
    }

    /// As the release workflow signs: openssl, with the other half of the key this build carries.
    #[test]
    fn the_release_workflows_signature_holds() {
        use base64::Engine;
        let signature = (base64::engine::general_purpose::STANDARD)
            .decode("MEYCIQCH+Xzdwthz8sSFUBZfA9DPBlAkn9NBjb4+TOZvl+52NwIhANr3GjXCnTAdTI/rGy8XtSz9D8sC3uOl06eUoxXdqWc+")
            .unwrap();
        let name = "Artoo-9.0.0-windows-x64.zip";
        let message = Place::AppImage(PathBuf::new()).signed(b"Artoo".to_vec(), name);
        signed(&message, &signature, &point_of(KEY)).unwrap();
    }

    #[test]
    fn an_appimage_is_known_by_its_own_mount() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("Artoo.AppImage");
        std::fs::write(&image, "").unwrap();
        let mount = dir.path().join("mount");
        let of = |exe: &Path| image_of(exe, Some(image.clone()), Some(mount.clone()));
        assert_eq!(of(&mount.join("usr/bin/artoo")), Some(image.clone()));
        assert_eq!(of(Path::new("/usr/bin/artoo")), None);
        assert_eq!(
            image_of(&mount.join("artoo"), None, Some(mount.clone())),
            None
        );
    }

    /// A package in `dir`, each of its files saying `says`; the program is a real one.
    fn package(dir: &Path, says: &str) {
        use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
        std::fs::create_dir_all(dir.join("licenses")).unwrap();
        let library = format!("{DLL_PREFIX}artoo_plugin_sdk{DLL_SUFFIX}");
        for file in ["README.md", "licenses/intellij-icons-NOTICE", &library] {
            std::fs::write(dir.join(file), says).unwrap();
        }
        let sleeps = if cfg!(windows) {
            "C:\\Windows\\System32\\PING.EXE"
        } else {
            "/bin/sleep"
        };
        std::fs::copy(sleeps, dir.join(PROGRAM)).unwrap();
        // macOS runs no copy of a system program under Apple's own signature.
        if cfg!(target_os = "macos") {
            run(Command::new("/usr/bin/codesign")
                .args(["--force", "--sign", "-"])
                .arg(dir.join(PROGRAM)))
            .unwrap();
        }
    }

    fn says(dir: &Path, file: &str) -> String {
        std::fs::read_to_string(dir.join(file)).unwrap()
    }

    /// The way of a package, its program running meanwhile: unpacked, put in place, the user's own file in the folder
    /// left, what is over cleared at the next start.
    #[test]
    fn a_folder_is_replaced_while_its_program_runs() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("Artoo");
        package(&home, "old");
        std::fs::write(home.join("mine.txt"), "mine").unwrap();
        let exe = home.join(PROGRAM);
        assert_eq!(folder_of(&exe), Some(home.clone()));
        let place = Place::Folder(home.clone(), exe.clone());

        // Packed as the release workflow does: one folder in it.
        let from = dir.path().join("pkg/artoo-9.0.0");
        package(&from, "new");
        std::fs::write(from.join("added.txt"), "new").unwrap();
        let file = dir.path().join("update.file");
        if cfg!(windows) {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
            for path in files_in(&from).unwrap() {
                let name = path.to_string_lossy().replace('\\', "/");
                zip.start_file(
                    format!("Artoo/{name}"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
                zip.write_all(&std::fs::read(from.join(path)).unwrap())
                    .unwrap();
            }
            zip.finish().unwrap();
        } else {
            run(Command::new("tar")
                .arg("-czf")
                .arg(&file)
                .arg("-C")
                .arg(dir.path().join("pkg"))
                .arg("artoo-9.0.0"))
            .unwrap();
        }

        let mut runs = Command::new(&exe)
            .args(if cfg!(windows) {
                vec!["-n", "30", "127.0.0.1"]
            } else {
                vec!["30"]
            })
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let new = ready(
            &place,
            &file,
            &Version::new(9, 0, 0),
            &dir.path().join("data"),
        )
        .unwrap();
        assert_eq!(says(&home, "README.md"), "old");
        replace(&new, &home, &home.join(format!("{OLD_FILES}1"))).unwrap();
        for file in ["README.md", "licenses/intellij-icons-NOTICE", "added.txt"] {
            assert_eq!(says(&home, file), "new");
        }
        assert_eq!(says(&home, "mine.txt"), "mine");
        assert!(runs.try_wait().unwrap().is_none(), "the old one runs on");
        // The new program runs too.
        let quick = if cfg!(windows) {
            vec!["-n", "1", "127.0.0.1"]
        } else {
            vec!["0"]
        };
        run(Command::new(&exe).args(quick)).unwrap();
        runs.kill().unwrap();
        runs.wait().unwrap();
        clear(&place);
        let left: Vec<_> = (std::fs::read_dir(&home).unwrap().flatten())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('.'))
            .collect();
        assert_eq!(left, Vec::<String>::new());
    }

    #[test]
    fn a_folder_one_file_of_which_cannot_be_put_is_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let (home, new) = (dir.path().join("home"), dir.path().join("new"));
        std::fs::create_dir_all(home.join("b")).unwrap();
        std::fs::create_dir_all(new.join("b")).unwrap();
        std::fs::write(home.join("a"), "old").unwrap();
        std::fs::write(new.join("a"), "new").unwrap();
        std::fs::write(new.join("b/c"), "new").unwrap();
        // A file stands where the old ones of `b` are to go.
        let aside = dir.path().join("aside");
        std::fs::create_dir(&aside).unwrap();
        std::fs::write(aside.join("b"), "").unwrap();
        assert!(replace(&new, &home, &aside).is_err());
        assert_eq!(says(&home, "a"), "old");
        assert!(!home.join("b/c").exists());
        // Nothing to put is a failure, not an update.
        std::fs::remove_dir_all(&new).unwrap();
        std::fs::create_dir(&new).unwrap();
        assert!(replace(&new, &home, &dir.path().join("o")).is_err());
    }

    /// The bundle's own way: its zip unpacked, taken only for its version.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_bundle_says_which_version_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let app = at("Artoo.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/Artoo")).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string>\
                 <key>CFBundleExecutable</key><string>Artoo</string>\
                 <key>CFBundleShortVersionString</key><string>9.0.0</string></dict></plist>"
            ),
        )
        .unwrap();
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app))
        .unwrap();
        run(Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&app)
            .arg(at("a.zip")))
        .unwrap();
        let place = Place::Bundle(PathBuf::new());
        let of = |v: Version| ready(&place, &at("a.zip"), &v, dir.path());
        assert!(of(Version::new(9, 0, 1)).is_err());
        assert!(of(Version::new(9, 0, 0)).unwrap().is_dir());
    }
}
