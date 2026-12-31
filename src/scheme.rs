//! `artoo://` links handed over by the system (`crate::address`): Artoo is what opens them. On macOS the bundle's
//! Info.plist says so (`bundle.sh`) and GPUI hands them to the app that runs. Windows and Linux start the program
//! with the link (`Artoo open artoo://…`, `crate::cli`), which each start of a release build tells them.

/// The system told that this Artoo opens the links; nothing on macOS, nor for a build made where it is run.
pub fn register() {
    #[cfg(any(windows, target_os = "linux"))]
    if !cfg!(debug_assertions) {
        std::thread::spawn(|| {
            if let Err(why) = tell() {
                artoo_core::applog::line(&format!("artoo:// links are not Artoo's here: {why}"));
            }
        });
    }
}

#[cfg(windows)]
fn tell() -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe()?;
    let open = format!("\"{}\" open \"%1\"", exe.display());
    let class = r"HKCU\Software\Classes\artoo";
    let command = format!(r"{class}\shell\open\command");
    for args in [
        [class, "/ve", "/d", "URL:Artoo"].as_slice(),
        &[class, "/v", "URL Protocol", "/d", ""],
        &[&command, "/ve", "/d", &open],
    ] {
        let done = std::process::Command::new("reg")
            .arg("add")
            .args(args)
            .arg("/f")
            .creation_flags(NO_WINDOW)
            .output()?;
        if !done.status.success() {
            return Err(std::io::Error::other(
                String::from_utf8_lossy(&done.stderr).trim().to_owned(),
            ));
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn tell() -> std::io::Result<()> {
    const FILE: &str = "artoo-links.desktop";
    // The AppImage itself, not the folder it is mounted on while it runs.
    let exe = match std::env::var_os("APPIMAGE") {
        Some(at) => at.into(),
        None => std::env::current_exe()?,
    };
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|d| d.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".local/share")))
        .ok_or_else(|| std::io::Error::other("there is no home folder"))?;
    let file = data.join("applications").join(FILE);
    let text = entry(&exe.display().to_string());
    if std::fs::read_to_string(&file).is_ok_and(|now| now == text) {
        return Ok(());
    }
    std::fs::create_dir_all(data.join("applications"))?;
    std::fs::write(&file, text)?;
    let done = std::process::Command::new("xdg-mime")
        .args(["default", FILE, "x-scheme-handler/artoo"])
        .output()?;
    match done.status.success() {
        true => Ok(()),
        false => Err(std::io::Error::other(
            String::from_utf8_lossy(&done.stderr).trim().to_owned(),
        )),
    }
}

/// The desktop entry that starts `exe` with a link, shown in no menu. In `Exec` a `%` is doubled and the quoted path's
/// `"`, `` ` ``, `$` and `\` are escaped, the backslashes once more as the entry's own.
#[cfg(any(target_os = "linux", test))]
fn entry(exe: &str) -> String {
    let mut path = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' => path.push_str(&format!("\\\\{c}")),
            '\\' => path.push_str("\\\\\\\\"),
            '%' => path.push_str("%%"),
            c => path.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Artoo\nExec=\"{path}\" open %u\nIcon=artoo\nNoDisplay=true\n\
         Terminal=false\nMimeType=x-scheme-handler/artoo;\n"
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_link_starts_the_program_whatever_its_path_holds() {
        let text = super::entry("/opt/My Apps/Artoo 100%.AppImage");
        assert!(text.contains("\nExec=\"/opt/My Apps/Artoo 100%%.AppImage\" open %u\n"));
        assert!(text.contains("\nMimeType=x-scheme-handler/artoo;\n"));
        assert!(super::entry("/a$b").contains("Exec=\"/a\\\\$b\" open %u"));
    }
}
