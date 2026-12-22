//! Plugins (#175): native libraries built against Artoo's SDK, loaded as the app starts, each installing what it
//! adds through the same registries a feature does. A plugin is checked before anything of it runs — its stamp
//! names the SDK it was built against, read from its file — and the plugins' page says what became of each (#176),
//! reached from the row at the foot of the spaces' menu. A theme plugin (#275, `themes`) is theme files alone: found,
//! installed and turned off the same way, its themes handed to the theme as it starts, nothing of it run.

mod card;
mod crash;
mod file;
mod load;
mod market;
mod page;
mod sample;
mod state;
mod themes;

use gpui::App;

/// Loads the plugins and offers their page. The app's last install, after every feature: a plugin finds
/// the registries filled and what the features offer, and a plugin's own services are offered before the next one
/// installs.
pub fn install(cx: &mut App) {
    let (plugins, crash) = load::load(cx);
    // A snapshot's sample plugins' notices, offered as a plugin's are (#197).
    sample::install(cx);
    // The plugins have installed: a source of notices is offered as one installs, never after (#196).
    artoo_shell_api::notices::close(cx);
    state::install(plugins, crash, cx);
}

/// `Artoo sdk-build`: the identity of the SDK file this app loaded (`LC_UUID`, the GNU build-id, the PE's link time
/// and size), which a release's SDK asset names. A plugin names the SDK's version instead (`artoo_plugin_api::SDK`).
pub fn print_sdk_build() {
    match file::sdk_build() {
        Some(build) => println!("{build}"),
        None => {
            eprintln!("This Artoo's SDK could not be read.");
            std::process::exit(1);
        }
    }
}
