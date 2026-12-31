//! GitLab and GitHub (#165): merge requests and pull requests, the ways to connect a host and its panel, the
//! welcome's way of connecting one (`welcome`), people's and comments' pictures. GitLab's side (`gitlab`) and GitHub's (`github`) implement the hosts' contract
//! (`hosts`), neither reaching into the other; what both use has its own module (`tokens`, `fixture`, `json`).

mod accounts;
pub(crate) mod avatars;
mod browser;
mod card;
mod connect;
#[cfg(test)]
mod editing_tests;
mod fixture;
mod github;
#[cfg(test)]
mod github_live;
mod gitlab;
mod hosts;
mod ide;
mod json;
mod kept;
mod lift;
mod own_token;
mod panel;
mod pictures;
mod runs;
mod shared;
mod team;
mod tokens;
mod welcome;

use artoo_core::{emoji, git, links, platform, search, storage};

use artoo_hosts_api::Hosts;
use std::sync::Arc;

/// Offers GitHub's and GitLab's kinds of host, the pictures the kit's markdown draws and the people its avatars show; each
/// tab's connect panel (`artoo_hosts_api::connect`) and the welcome's Connect GitLab or GitHub.
pub fn install(cx: &mut gpui::App) {
    fetch_tokens();
    for (order, kind) in hosts::kinds() {
        artoo_hosts_api::add_kind(cx, order, kind);
    }
    artoo_hosts_api::team::provide(cx, Arc::new(team::Held));
    artoo_ui_kit::pictures::provide(cx, Arc::new(pictures::WebPictures));
    artoo_ui_kit::people::provide(Arc::new(avatars::Avatars));
    artoo_shell_api::add_settings_section(
        cx,
        artoo_shell_api::settings::Section {
            id: artoo_hosts_api::connect::SETTINGS,
            title: "Accounts",
            icon: "users",
            order: 50,
        },
    );
    artoo_shell_api::add_setting(
        cx,
        artoo_shell_api::settings::Named::new(
            artoo_hosts_api::connect::SETTINGS,
            "Hosts and their tokens",
        )
        .words("token sign in login merge requests gitlab github ssh password"),
    );
    artoo_shell_api::add_parts(cx, |frame, _, cx| panel::parts(frame, cx));
    artoo_shell_api::add_parts(cx, |frame, _, cx| welcome::parts(frame, cx));
}

/// A fetch whose own way in is refused asks again over HTTPS with the host's token, where there is one (#261): one
/// credential for the API and for fetch.
fn fetch_tokens() {
    git::fetch::set_tokens(|web| {
        let token = hosts::of(web).token()?;
        Some(git::fetch::Token {
            user: if web.github {
                "x-access-token"
            } else {
                "oauth2"
            },
            secret: token,
        })
    });
}

/// GitLab and GitHub, for a mode without a window.
pub fn hosts() -> Arc<dyn Hosts> {
    fetch_tokens();
    Arc::new(artoo_hosts_api::Kinds::new(
        hosts::kinds().into_iter().map(|(_, k)| k).collect(),
    ))
}

/// A test's fixture standing in for both hosts, on its thread (`fixture::TEST_FIXTURE`); `None` takes it back.
#[cfg(any(test, feature = "sandbox"))]
pub fn test_fixture(dir: Option<std::path::PathBuf>) {
    fixture::TEST_FIXTURE.with(|f| *f.borrow_mut() = dir);
}

/// Forgets what the hosts keep for 15 minutes (who the token is, members, labels, milestones, the project): a test
/// that counts requests starts from a cold cache.
#[doc(hidden)]
pub fn forget_kept() {
    kept::forget();
    shared::forget();
}

/// Forgets the reads shared for 3 seconds (`shared`): a test that counts one action's requests starts from none.
#[doc(hidden)]
pub fn forget_reads() {
    shared::forget();
}
