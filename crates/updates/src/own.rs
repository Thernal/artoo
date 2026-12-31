//! Artoo putting a newer Artoo in its own place, on macOS: the release's zip and its signature downloaded, the
//! signature checked with the key this build carries (`update-key.pub`; the other half signs in the release workflow),
//! the app unpacked, and at Restart — or as Artoo quits — swapped with the one that runs. What Artoo downloads itself
//! has no quarantine mark, so macOS opens it as it opened this one. Elsewhere, and where the app cannot be replaced (a
//! build run in place, a disk image, a folder of another user's), the card offers the download page as before.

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

/// A release's app for macOS: where its zip and the zip's signature are.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Build {
    pub zip: String,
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
    /// Checked and unpacked: Restart puts `app` in this one's place.
    Ready {
        version: Version,
        app: PathBuf,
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
    let zip = zip_in(dir);
    let here = std::fs::metadata(zip.with_extension("zip.dl"))
        .or_else(|_| std::fs::metadata(&zip))
        .map_or(0, |m| m.len());
    if size == 0 {
        return 0.;
    }
    (here as f64 / size as f64).clamp(0., 1.) as f32
}

/// Whether Artoo can put `release` in its own place.
pub(crate) fn can(release: &Release) -> bool {
    release.build.is_some() && (std::env::var_os("ARTOO_SNAPSHOT").is_some() || here().is_some())
}

/// The app this process runs from, when it can be replaced.
fn here() -> Option<&'static Path> {
    static HERE: OnceLock<Option<PathBuf>> = OnceLock::new();
    HERE.get_or_init(|| {
        let app =
            cfg!(target_os = "macos").then(|| bundle_of(&std::env::current_exe().ok()?))??;
        writable(app.parent()?).then_some(app)
    })
    .as_deref()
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

fn zip_in(dir: &Path) -> PathBuf {
    dir.join("Artoo.zip")
}

/// Called once as the app starts: clears what the last update left, and puts a ready one in place as Artoo quits.
pub(crate) fn install(cx: &mut App) {
    if std::env::var_os("ARTOO_SNAPSHOT").is_some() {
        return;
    }
    cx.background_executor()
        .spawn(async {
            if let Some(root) = root() {
                let _ = std::fs::remove_dir_all(root);
            }
            if let Some(app) = here() {
                let _ = std::fs::remove_dir_all(app.with_file_name(OLD));
                let _ = std::fs::remove_dir_all(app.with_file_name(NEW));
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
            get(&build, &of, &dir)
        });
        let result = loop {
            let tick = cx.background_executor().timer(Duration::from_millis(250));
            match race(&mut got, tick).await {
                Some(result) => break result,
                None => cx.update(|cx| cx.refresh_windows()),
            }
        };
        set(match result {
            Ok(app) => State::Ready { version, app },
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
        Ok(()) => cx.restart(),
        Err(why) => {
            applog::line(&format!("update {version}: not put in place: {why}"));
            set(State::Failed { version, why });
            cx.refresh_windows();
        }
    }
}

/// Swaps the ready app with this one, once.
fn put_in_place() -> Result<(), String> {
    let State::Ready { app: new, .. } =
        std::mem::take(&mut *STATE.lock().unwrap_or_else(|e| e.into_inner()))
    else {
        return Ok(());
    };
    let app = here().ok_or("this Artoo cannot be replaced where it is")?;
    let aside = new.with_file_name(OLD);
    swap(&new, app, &aside).map_err(|e| match e.kind() {
        ErrorKind::PermissionDenied => {
            "macOS did not let Artoo replace itself. Allow Artoo in System Settings → \
                                        Privacy & Security → App Management, then try again"
                .to_owned()
        }
        _ => format!("it could not be put in {}: {e}", app.display()),
    })
}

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

/// The app of `version`, out of its zip in `dir`, once the zip's signature holds.
fn get(build: &Build, version: &Version, dir: &Path) -> Result<PathBuf, String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip = zip_in(dir);
    let signature = dir.join("Artoo.zip.sig");
    // The signature first: a release without one costs no download.
    download(&build.signature, &signature, 4096, 60)?;
    download(&build.zip, &zip, MOST, 30 * 60)?;
    let app = signed(&zip, &signature, KEY, dir).and_then(|()| unpack(&zip, dir))?;
    is_artoo(&app, version)?;
    let _ = std::fs::remove_file(&zip);
    Ok(app)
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

/// Whether `signature` is `zip`'s by the key's other half: macOS's own openssl, as `install.sh` asks it.
fn signed(zip: &Path, signature: &Path, key: &str, dir: &Path) -> Result<(), String> {
    let public = dir.join("key.pub");
    std::fs::write(&public, key).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-verify"])
        .arg(&public)
        .arg("-signature")
        .arg(signature)
        .arg(zip))
    .map(|_| ())
    .map_err(|_| "its signature is not Artoo's, so it was not installed".to_owned())
}

fn unpack(zip: &Path, dir: &Path) -> Result<PathBuf, String> {
    let into = dir.join("new");
    run(Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(zip)
        .arg(&into))
    .map_err(|e| format!("it could not be unpacked: {e}"))?;
    Ok(into.join("Artoo.app"))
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
        let zip = zip_in(dir.path());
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

    /// The whole way of a zip, with a key of the test's own: a good one, one changed after it was signed, and a signed
    /// one of another version.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_zip_is_taken_only_as_it_was_signed_and_only_for_its_version() {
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
        let openssl = |args: &[&str]| {
            run(Command::new("/usr/bin/openssl")
                .current_dir(dir.path())
                .args(args))
            .unwrap()
        };
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app))
        .unwrap();
        run(Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&app)
            .arg(at("a.zip")))
        .unwrap();
        openssl(&[
            "ecparam",
            "-name",
            "prime256v1",
            "-genkey",
            "-noout",
            "-out",
            "k",
        ]);
        openssl(&["ec", "-in", "k", "-pubout", "-out", "k.pub"]);
        openssl(&["dgst", "-sha256", "-sign", "k", "-out", "a.sig", "a.zip"]);
        let key = std::fs::read_to_string(at("k.pub")).unwrap();

        signed(&at("a.zip"), &at("a.sig"), &key, dir.path()).unwrap();
        // Another key's: the one this build carries.
        assert!(signed(&at("a.zip"), &at("a.sig"), KEY, dir.path()).is_err());
        let out = unpack(&at("a.zip"), dir.path()).unwrap();
        is_artoo(&out, &Version::new(9, 0, 0)).unwrap();
        assert!(is_artoo(&out, &Version::new(9, 0, 1)).is_err());

        let mut bytes = std::fs::read(at("a.zip")).unwrap();
        bytes[40] ^= 1;
        std::fs::write(at("a.zip"), bytes).unwrap();
        assert!(signed(&at("a.zip"), &at("a.sig"), &key, dir.path()).is_err());
    }
}
