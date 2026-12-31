//! Artoo — review commits and force-pushed branch versions without an IDE. See README.md.

// A GUI app on Windows: no console window behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]

// The plugins' SDK (#175): GPUI, the core, the kit and the contracts once in the process, in a shared library a plugin
// loads into too. Named here, the app links them from it rather than its own copy.
extern crate artoo_plugin_sdk;

mod address;
mod cli;
mod scheme;
mod ui;

/// The agents' models: the comments between the reviewer and an agent, what goes over their folder.
use artoo_agents_api::{bus, comment};
use artoo_core::{
    applog, editor, files, git, labels, links, markdown, mddiff, platform, rank, rows, storage,
    symbols, textedit,
};
/// The hosts' models (a request, a thread, a draft…), by the name the views knew them by before #165.
use artoo_hosts_api as mr;
use artoo_ui_kit::file_icons;
use std::path::PathBuf;

fn main() {
    // An explicit path opens just that folder (a repository or not, #75); without one the window comes back as it was
    // left (the tabs of the last session), or offers to open one.
    // What an agent runs in its chat (`claude mcp add artoo -- <this> mcp`): no window.
    // A snapshot is the same build on every commit: the gallery compares its pictures across them (Settings → About,
    // a report's form).
    let snapshot = cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some();
    artoo_core::set_commit(if snapshot {
        "0000000"
    } else {
        env!("ARTOO_COMMIT")
    });
    artoo_core::set_version(env!("CARGO_PKG_VERSION"));
    applog::catch_panics();
    match std::env::args().nth(1).as_deref() {
        Some("mcp") => return artoo_agents::serve_mcp(artoo_hosts::hosts()),
        Some("agent-watch") => return artoo_agents::watch(),
        // `artoo .`, `artoo main..feature` in a terminal, through the script on its PATH.
        Some("open") => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            std::process::exit(cli::open(&args));
        }
        // The identity of the SDK file this app loaded, which a release's SDK asset names (#175).
        Some("sdk-build") => return artoo_plugins::print_sdk_build(),
        _ => {}
    }
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_dir() || git::Repo::open(p).is_ok());
    artoo_core::platform::thin_text();
    ui::run(path, install);
}

/// Every feature wired in, before any window.
fn install(cx: &mut gpui::App) {
    // The frame's renderers first: what the tabs draw around the features' pieces.
    artoo_shell::install(cx);
    artoo_hosts::install(cx);
    artoo_agents::install(cx);
    artoo_updates::install(cx);
    artoo_reports::install(cx);
    artoo_appearance::install(cx);
    artoo_code::install(cx);
    artoo_review::install(cx);
    // The requests' pieces of the item page before the branches': a request's identity over a branch's.
    artoo_requests::install(cx);
    artoo_branches::install(cx);
    artoo_images::install(cx);
    // The plugins last: each finds what the features offer.
    artoo_plugins::install(cx);
}

#[cfg(test)]
mod tests {
    /// The core is another crate now (#165): its `cfg!(test)` is false here, so its guard must hold through
    /// the `sandbox` feature the dev-dependencies turn on, or these tests would write the user's data folder.
    #[test]
    fn the_cores_test_guard_holds_in_the_apps_tests() {
        assert!(crate::platform::sandboxed());
    }
}
