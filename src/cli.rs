//! `artoo` in the terminal (the owner, 2026-12-25; built 2026-12-30): `artoo .` opens a folder, `artoo main..feature`
//! compares two refs of the repository it is run in, in the window that runs, brought to the front, or in one it
//! starts. The command is a small script on the PATH which Artoo writes when asked (`install`), running this program
//! with `open`.

use artoo_agents_api::bus::What;
use artoo_core::git::Repo;
use std::path::{Path, PathBuf};

const USAGE: &str = "\
artoo [folder]      open a folder, this one when none is named
artoo main..feature compare two refs, as git diff does; main...feature since they parted
artoo feature       compare a branch, tag or commit with what is checked out, since they parted
artoo artoo://...   open a link to a page of Artoo";

/// What the script says of itself: only a file with it is written over.
#[cfg(unix)]
const MARK: &str = "# The `artoo` command: Artoo wrote this file.";

/// `artoo open <args>`: what it asked for shown, else why not on stderr. The process's exit code.
pub fn open(args: &[String]) -> i32 {
    if let [link] = args
        && crate::address::Address::parse(link).is_some()
    {
        if let Err(why) = artoo_agents::show_address(link) {
            eprintln!("artoo: {why}");
            return 1;
        }
        return 0;
    }
    let here = std::env::current_dir().unwrap_or_default();
    match asked(&here, args) {
        Ok(None) => println!("{USAGE}"),
        Ok(Some((project, changes))) => {
            if let Err(why) = artoo_agents::show(project, changes) {
                eprintln!("artoo: {why}");
                return 1;
            }
        }
        Err(why) => {
            eprintln!("artoo: {why}");
            return 1;
        }
    }
    0
}

/// The folder to open and the comparison on it that `args`, typed in folder `here`, ask for; `None` for the usage.
fn asked(here: &Path, args: &[String]) -> Result<Option<(PathBuf, Option<What>)>, String> {
    let arg = match args {
        [] => ".",
        [one] if matches!(one.as_str(), "-h" | "--help" | "help") => return Ok(None),
        [one] => one.as_str(),
        _ => return Err(format!("one folder or one comparison at a time\n{USAGE}")),
    };
    let path = here.join(arg);
    if path.is_dir() {
        // A folder of a repository opens the repository.
        let root = Repo::open(&path).map(|r| r.root());
        let folder = root.or_else(|_| path.canonicalize());
        return folder
            .map(|folder| Some((folder, None)))
            .map_err(|e| format!("{}: {e}", path.display()));
    }
    let repo =
        Repo::open(here).map_err(|_| format!("{arg}: no such folder, and no repository here"))?;
    let (base, head, direct) = match (arg.split_once("..."), arg.split_once("..")) {
        (Some((a, b)), _) => (a, b, false),
        (_, Some((a, b))) => (a, b, true),
        _ => ("HEAD", arg, false),
    };
    // A side left out is what is checked out, as git has it.
    let side = |name: &str| {
        let name = if name.is_empty() { "HEAD" } else { name };
        let id = (repo.resolve(name)).map_err(|_| format!("{name}: no such folder or ref"))?;
        // `HEAD` moves with every checkout: the page is named for the branch it is now.
        let said = match name {
            "HEAD" => repo.head_branch().unwrap_or_else(|| id.to_string()),
            name => name.to_owned(),
        };
        Ok::<_, String>((said, id.to_string()))
    };
    let ((base, base_id), (head, head_id)) = (side(base)?, side(head)?);
    let changes = What::Compare {
        base,
        base_id,
        head,
        head_id,
        direct,
    };
    Ok(Some((repo.root(), Some(changes))))
}

/// The command written where the terminal finds it: the first of the usual folders this user may write to. Where it
/// is, and whether that folder is one a terminal looks in without being told.
#[cfg(unix)]
pub fn install() -> Result<(PathBuf, bool), String> {
    let home = std::env::home_dir().ok_or("There is no home folder")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let usual = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    let mut why = String::new();
    for dir in &usual {
        // Not there, or not ours to write to: the next one.
        if !dir.is_dir() {
            continue;
        }
        match write(dir, &exe) {
            Ok(at) => return Ok((at, true)),
            Err(e) => why = e,
        }
    }
    let own = home.join(".local/bin");
    let on_path = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir == own));
    std::fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
    (write(&own, &exe).map(|at| (at, on_path))).map_err(|e| if why.is_empty() { e } else { why })
}

#[cfg(not(unix))]
pub fn install() -> Result<(PathBuf, bool), String> {
    Err("The artoo command is for macOS and Linux".to_owned())
}

/// The script in `dir`, running `exe`; another program's `artoo` there is left alone.
#[cfg(unix)]
fn write(dir: &Path, exe: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let at = dir.join("artoo");
    if at.symlink_metadata().is_ok()
        && !std::fs::read_to_string(&at).is_ok_and(|text| text.contains(MARK))
    {
        return Err(format!("{} is another program's", at.display()));
    }
    let exe = artoo_core::platform::shell_quote(&exe.display().to_string());
    let text = format!("#!/bin/sh\n{MARK}\nexec {exe} open \"$@\"\n");
    let fail = |e: std::io::Error| format!("{}: {e}", at.display());
    std::fs::write(&at, text).map_err(fail)?;
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).map_err(fail)?;
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, args: &[&str]) {
        let done = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?}");
    }

    fn ask(here: &Path, arg: &str) -> Result<(PathBuf, Option<What>), String> {
        asked(here, &[arg.to_owned()]).map(Option::unwrap)
    }

    #[test]
    fn a_folder_a_range_and_a_branch_are_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main"]);
        std::fs::create_dir(root.join("docs")).unwrap();
        git(root, &["commit", "-q", "--allow-empty", "-m", "One"]);
        git(root, &["branch", "feature"]);
        let top = Repo::open(root).unwrap().root();
        // A folder inside is its repository.
        assert_eq!(ask(root, "docs").unwrap(), (top.clone(), None));
        assert_eq!(asked(root, &[]).unwrap(), Some((top.clone(), None)));
        let sides = |arg: &str| match ask(root, arg).unwrap() {
            (
                at,
                Some(What::Compare {
                    base, head, direct, ..
                }),
            ) => {
                assert_eq!(at, top);
                (base, head, direct)
            }
            other => panic!("{other:?}"),
        };
        let named = |a: &str, b: &str, direct| (a.to_owned(), b.to_owned(), direct);
        assert_eq!(sides("main..feature"), named("main", "feature", true));
        assert_eq!(sides("main...feature"), named("main", "feature", false));
        assert_eq!(sides("feature"), named("main", "feature", false));
        assert_eq!(sides("feature.."), named("feature", "main", true));
        assert!(ask(root, "gone..main").unwrap_err().contains("gone"));
        assert!(ask(root, "gone").is_err());
        // A folder that is no repository opens as it is; a ref there is none.
        let plain = tempfile::tempdir().unwrap();
        let at = plain.path().canonicalize().unwrap();
        assert_eq!(ask(plain.path(), ".").unwrap(), (at, None));
        assert!(ask(plain.path(), "main..x").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_command_is_written_and_another_programs_left() {
        let dir = tempfile::tempdir().unwrap();
        let at = write(dir.path(), Path::new("/Apps/It's Artoo")).unwrap();
        let text = std::fs::read_to_string(&at).unwrap();
        assert!(
            text.ends_with("exec '/Apps/It'\\''s Artoo' open \"$@\"\n"),
            "{text}"
        );
        // Its own is written over; another's is not.
        write(dir.path(), Path::new("/Apps/Artoo")).unwrap();
        std::fs::write(&at, "#!/bin/sh\necho theirs\n").unwrap();
        assert!(write(dir.path(), Path::new("/Apps/Artoo")).is_err());
        assert!(std::fs::read_to_string(&at).unwrap().contains("theirs"));
    }
}
