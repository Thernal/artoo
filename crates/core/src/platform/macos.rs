//! macOS: the Dock icon, `~/Library/Application Support` and editors' app bundles.

use std::path::PathBuf;

/// The traffic lights sit on the app's own title bar.
pub const MAC: bool = true;

pub const TRANSPARENT_TITLEBAR: bool = true;
pub const TITLEBAR_INSET: f32 = 78.;

/// A bundle (`./bundle.sh`) carries the icon itself; this sets it for a bare binary (`cargo run`,
/// `./run.sh`), where macOS would show the generic executable.
pub fn set_icon() {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(include_bytes!("../../../../assets/icon.png"));
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        // SAFETY: called on the main thread with a valid image.
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }
}

/// The Dock icon's badge (#196): `count` when there is something, none at zero.
pub fn dock_badge(count: usize) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let label = (count > 0).then(|| NSString::from_str(&count.to_string()));
    NSApplication::sharedApplication(mtm)
        .dockTile()
        .setBadgeLabel(label.as_deref());
}

/// Artoo's own `AppleFontSmoothing` 0: gpui reads it (the app's domain first) when it draws its first glyph.
pub fn thin_text() {
    let defaults = objc2_foundation::NSUserDefaults::standardUserDefaults();
    defaults.setInteger_forKey(
        0,
        &objc2_foundation::NSString::from_str("AppleFontSmoothing"),
    );
}

/// The alert sound the person chose in System Settings → Sound.
pub fn alert_sound() {
    objc2_app_kit::NSBeep();
}

/// Whether macOS lets Artoo post notifications (#196): `Some(false)` when the person turned them off for it in System
/// Settings, `Some(true)` when allowed, `None` when not asked yet or not known — a binary outside a bundle has no
/// notification center (asking aborts, as GPUI's own guard says). It waits for macOS's answer: off the window's
/// thread.
pub fn notifications_allowed() -> Option<bool> {
    use block2::RcBlock;
    use objc2_foundation::NSBundle;
    use objc2_user_notifications::{
        UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter,
    };
    use std::ptr::NonNull;
    use std::sync::mpsc;
    use std::time::Duration;

    NSBundle::mainBundle().bundleIdentifier()?;
    let (send, answer) = mpsc::channel();
    let done = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: macOS hands a valid settings object for the call.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        let _ = send.send(status);
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&done);
    match answer.recv_timeout(Duration::from_secs(2)).ok()? {
        UNAuthorizationStatus::Denied => Some(false),
        UNAuthorizationStatus::NotDetermined => None,
        _ => Some(true),
    }
}

/// System Settings → Notifications, at Artoo's own row where macOS can.
pub const NOTIFICATION_SETTINGS: &str = "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=io.github.thernal.artoo";

/// Whether System Settings → Accessibility → Display → Reduce motion is on (#56).
pub fn reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// The key window as a PNG, at its nominal size (#118): the app's own window, so no screen
/// recording permission is asked for; `None` when it cannot be taken.
pub fn window_picture() -> Option<Vec<u8>> {
    use core_graphics::geometry::{CGPoint, CGRect, CGSize};
    use core_graphics::window::{
        create_image, kCGWindowImageBoundsIgnoreFraming, kCGWindowImageNominalResolution,
        kCGWindowListOptionIncludingWindow,
    };
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let mtm = MainThreadMarker::new()?;
    let app = NSApplication::sharedApplication(mtm);
    let window = app.keyWindow().or_else(|| app.mainWindow())?;
    let number = u32::try_from(window.windowNumber())
        .ok()
        .filter(|n| *n > 0)?;
    // CGRectNull: the window's own bounds.
    let null = CGRect::new(
        &CGPoint::new(f64::INFINITY, f64::INFINITY),
        &CGSize::new(0., 0.),
    );
    let shot = create_image(
        null,
        kCGWindowListOptionIncludingWindow,
        number,
        kCGWindowImageBoundsIgnoreFraming | kCGWindowImageNominalResolution,
    )?;
    let (width, height, row) = (shot.width(), shot.height(), shot.bytes_per_row());
    if shot.bits_per_pixel() != 32 || width == 0 || height == 0 {
        return None;
    }
    let data = shot.data();
    let bytes = data.bytes();
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let line = bytes.get(y * row..y * row + width * 4)?;
        // In memory B G R A (32-bit little-endian, alpha first).
        for [b, g, r, a] in line.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[*r, *g, *b, *a]);
        }
    }
    let picture = image::RgbaImage::from_raw(width as u32, height as u32, rgba)?;
    let mut png = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

pub fn data_dir() -> Option<PathBuf> {
    support("Artoo")
}

/// Where GitLance, the name Artoo had, kept it.
pub fn old_data_dir() -> Option<PathBuf> {
    support("GitLance")
}

fn support(name: &str) -> Option<PathBuf> {
    Some(
        std::env::home_dir()?
            .join("Library/Application Support")
            .join(name),
    )
}

/// The launcher inside the editor's bundle under `/Applications` or `~/Applications`, so nothing
/// has to be installed on the PATH.
pub fn launcher(launcher: &super::Launcher) -> Option<PathBuf> {
    let dirs = [
        PathBuf::from("/Applications"),
        std::env::home_dir()?.join("Applications"),
    ];
    dirs.iter().find_map(|dir| {
        std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (name.starts_with(launcher.bundle) && name.ends_with(".app"))
                .then(|| e.path().join(launcher.in_bundle))
                .filter(|p| p.exists())
        })
    })
}

/// Makes `file` readable and writable by its owner only (a token).
pub fn owner_only(file: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))
}

/// Whether process `pid` still runs.
pub fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the process exists and may be signalled.
    let r = unsafe { libc::kill(pid as libc::pid_t, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Starts Artoo, `exe`, on `project` (#153): inside its app bundle through Launch Services, in
/// the background so it takes no keys from the reviewer; a bare program detached from the caller.
pub fn launch(exe: &std::path::Path, project: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    if let Some(app) = exe
        .ancestors()
        .find(|a| a.extension().is_some_and(|x| x == "app"))
    {
        let status = Command::new("open")
            .args(["-g", "-a"])
            .arg(app)
            .arg("--args")
            .arg(project)
            .status()?;
        return if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other("macOS did not start it"))
        };
    }
    Command::new(exe)
        .arg(project)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
}

/// Terminal.app, through AppleScript: a new window that runs the command in a login shell.
pub fn open_terminal(dir: &std::path::Path, program: &str, arg: &str) -> std::io::Result<()> {
    let command = format!(
        "cd {} && {program} {}",
        super::shell_quote(&dir.display().to_string()),
        super::shell_quote(arg)
    );
    let script = format!(
        "tell application \"Terminal\"\n activate\n do script \"{}\"\nend tell",
        command.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let status = std::process::Command::new("osascript")
        .args(["-e", &script])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("Terminal did not start it"))
    }
}

pub const WATCHES_TREES: bool = true;

pub const NAMES_APPS: bool = true;

/// The apps Launch Services says open `file`, the default first (#78).
pub fn apps_for(file: &std::path::Path) -> Vec<(String, PathBuf)> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    let workspace = NSWorkspace::sharedWorkspace();
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.display().to_string()));
    let path = |u: &NSURL| u.path().map(|p| PathBuf::from(p.to_string()));
    let mut apps: Vec<PathBuf> = workspace
        .URLForApplicationToOpenURL(&url)
        .and_then(|u| path(&u))
        .into_iter()
        .collect();
    for u in workspace.URLsForApplicationsToOpenURL(&url).iter() {
        if let Some(p) = path(&u)
            && !apps.contains(&p)
        {
            apps.push(p);
        }
    }
    apps.into_iter()
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p)))
        .collect()
}

/// `open -a <app> <file>`, or `open <file>` for the default.
pub fn open_with(file: &std::path::Path, app: Option<&std::path::Path>) -> std::io::Result<()> {
    let mut open = std::process::Command::new("open");
    if let Some(app) = app {
        open.arg("-a").arg(app);
    }
    open.arg(file).spawn().map(|_| ())
}

pub fn preview() -> Option<PathBuf> {
    [
        "/System/Applications/Preview.app",
        "/Applications/Preview.app",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.exists())
}

/// IntelliJ IDEA, PyCharm and the rest under `JetBrains/`, Android Studio under `Google/`.
pub fn ide_config_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    let support = home.join("Library/Application Support");
    vec![support.join("JetBrains"), support.join("Google")]
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecKeychainFindGenericPassword(
        keychains: *const std::ffi::c_void,
        service_length: u32,
        service: *const std::ffi::c_char,
        account_length: u32,
        account: *const std::ffi::c_char,
        password_length: *mut u32,
        password: *mut *mut std::ffi::c_void,
        item: *mut *mut std::ffi::c_void,
    ) -> i32;
    fn SecKeychainItemFreeContent(
        attributes: *mut std::ffi::c_void,
        data: *mut std::ffi::c_void,
    ) -> i32;
    fn SecKeychainAddGenericPassword(
        keychain: *const std::ffi::c_void,
        service_length: u32,
        service: *const std::ffi::c_char,
        account_length: u32,
        account: *const std::ffi::c_char,
        password_length: u32,
        password: *const std::ffi::c_void,
        item: *mut *mut std::ffi::c_void,
    ) -> i32;
    fn SecKeychainItemModifyAttributesAndData(
        item: *mut std::ffi::c_void,
        attributes: *const std::ffi::c_void,
        length: u32,
        data: *const std::ffi::c_void,
    ) -> i32;
    fn SecKeychainItemDelete(item: *mut std::ffi::c_void) -> i32;
}

/// The item of `service`, found without its secret; the caller releases it.
fn keychain_item(service: &str) -> Option<*mut std::ffi::c_void> {
    let mut item = std::ptr::null_mut();
    // SAFETY: the service's bytes outlive the call; no secret asked.
    let status = unsafe {
        SecKeychainFindGenericPassword(
            std::ptr::null(),
            service.len() as u32,
            service.as_ptr().cast(),
            0,
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut item,
        )
    };
    (status == 0 && !item.is_null()).then_some(item)
}

/// Keeps `secret` as `service`'s item, replacing the one there; whether it was kept.
pub fn keychain_write(service: &str, secret: &str) -> bool {
    if let Some(item) = keychain_item(service) {
        // SAFETY: the item found above, its secret's bytes outliving the call; released once.
        let status = unsafe {
            let status = SecKeychainItemModifyAttributesAndData(
                item,
                std::ptr::null(),
                secret.len() as u32,
                secret.as_ptr().cast(),
            );
            CFRelease(item);
            status
        };
        return status == 0;
    }
    let account = "Artoo";
    // SAFETY: every buffer outlives the call; the item is not asked back.
    let status = unsafe {
        SecKeychainAddGenericPassword(
            std::ptr::null(),
            service.len() as u32,
            service.as_ptr().cast(),
            account.len() as u32,
            account.as_ptr().cast(),
            secret.len() as u32,
            secret.as_ptr().cast(),
            std::ptr::null_mut(),
        )
    };
    status == 0
}

/// Takes `service`'s item out of the Keychain, when there is one.
pub fn keychain_delete(service: &str) {
    if let Some(item) = keychain_item(service) {
        // SAFETY: the item found above, deleted and released once.
        unsafe {
            SecKeychainItemDelete(item);
            CFRelease(item);
        }
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(item: *const std::ffi::c_void);
}

/// Only the item is asked for, not its secret: the Keychain shows nothing.
pub fn keychain_has(service: &str) -> bool {
    let mut item = std::ptr::null_mut();
    // SAFETY: the service's bytes outlive the call; no account, no secret asked; the item found is
    // released once.
    let status = unsafe {
        SecKeychainFindGenericPassword(
            std::ptr::null(),
            service.len() as u32,
            service.as_ptr().cast(),
            0,
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut item,
        )
    };
    if !item.is_null() {
        // SAFETY: an item the call returned, released once.
        unsafe { CFRelease(item) };
    }
    status == 0
}

/// The call JetBrains IDEs make themselves; for another app's item macOS asks the developer, and
/// the call returns once they answered.
pub fn keychain_read(service: &str) -> Option<String> {
    let (mut length, mut data) = (0u32, std::ptr::null_mut());
    // SAFETY: the service's bytes outlive the call; the secret returned is copied, then freed with
    // the Keychain's own call.
    let status = unsafe {
        SecKeychainFindGenericPassword(
            std::ptr::null(),
            service.len() as u32,
            service.as_ptr().cast(),
            0,
            std::ptr::null(),
            &mut length,
            &mut data,
            std::ptr::null_mut(),
        )
    };
    if status != 0 || data.is_null() {
        return None;
    }
    // SAFETY: `data` holds `length` bytes until it is freed below.
    let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), length as usize) }.to_vec();
    // SAFETY: the secret the call returned, freed once.
    unsafe { SecKeychainItemFreeContent(std::ptr::null_mut(), data) };
    String::from_utf8(bytes).ok()
}
