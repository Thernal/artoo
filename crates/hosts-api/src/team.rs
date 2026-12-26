//! Plugins from private hosts (#179): the hosts Artoo holds a token for, and a read-only search of their repositories
//! with a topic. Nothing here writes to a host: it lists which hosts are connected and what a search finds on one.
//! And GitHub's public pages read as the account signed in to there (`github`), for its higher limit.
//!
//! - `team::get(cx)` is what searches; the hosts' crate provides it (`provide`), the plugins' page asks it.
//! - Every call blocks (curl): off the window's thread.

use anyhow::Result;
use artoo_core::http::{HttpError, Response};
use gpui::{App, Global};
use std::sync::Arc;

/// A host Artoo holds a token for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamHost {
    /// Without the scheme: `github.com`, `gitlab.payments-platform-eng.example.com`.
    pub host: String,
    /// Whose token it is, by username (`you`); empty when not known.
    pub who: String,
    /// What it holds: `Private repositories` on GitHub, `Projects and their releases` on GitLab.
    pub holds: String,
}

/// A repository the topic was found on.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TeamRepo {
    /// `owner/name` (GitLab: `group/project`).
    pub full_name: String,
    /// Its name alone.
    pub name: String,
    pub owner: String,
    pub description: String,
    pub stars: u64,
    pub url: String,
    pub license: String,
    /// Its last push, seconds since the epoch; 0 unknown.
    pub pushed: i64,
    /// Visible only to those with access.
    pub private: bool,
}

/// A file a release holds, as the host names it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TeamAsset {
    pub name: String,
    /// What `Team::download` takes to fetch it: the host's own address for the file, not a public one.
    pub url: String,
}

/// A repository's latest release.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TeamRelease {
    /// `v0.9.2`.
    pub tag: String,
    /// Seconds since the epoch; 0 unknown.
    pub published: i64,
    pub assets: Vec<TeamAsset>,
}

/// What can be read of the hosts held.
pub trait Team: Send + Sync {
    /// The hosts a token is held for, as known now: nothing is asked of a host.
    fn hosts(&self) -> Vec<TeamHost>;

    /// The repositories `host`'s token can see that carry `topic`: a read.
    fn search(&self, host: &str, topic: &str) -> Result<Vec<TeamRepo>>;

    /// `repo`'s (`owner/name`) latest release with the token's view of it; none when it has no release: a read.
    fn release(&self, host: &str, repo: &str) -> Result<Option<TeamRelease>>;

    /// `repo`'s README as written; none when it has none: a read.
    fn readme(&self, host: &str, repo: &str) -> Result<Option<String>>;

    /// An asset's bytes into the file `to`, with the token: a read. `url` is a `TeamAsset`'s.
    fn download(&self, host: &str, url: &str, to: &std::path::Path) -> Result<()>;

    /// Anything public on GitHub's API (`url` under `GITHUB`), as the account signed in to on github.com when there is
    /// one: GitHub gives an account 5,000 calls an hour, an address without one 60. Without an account, or when GitHub
    /// does not take its token for this, asked without: a read.
    fn github(&self, url: &str, accept: &str) -> std::result::Result<Response, HttpError>;
}

/// GitHub's API, all `Team::github` reads from.
pub const GITHUB: &str = "https://api.github.com/";

/// `Team::github`, or the same read without an account when no feature offered one.
pub fn github(
    team: Option<&dyn Team>,
    url: &str,
    accept: &str,
) -> std::result::Result<Response, HttpError> {
    match team {
        Some(team) => team.github(url, accept),
        None => artoo_core::http::send(&github_request(url, accept)),
    }
}

/// The read without an account.
pub fn github_request(url: &str, accept: &str) -> artoo_core::http::Request {
    artoo_core::http::Request::get(url)
        .header("Accept", accept)
        .header("User-Agent", format!("Artoo/{}", env!("CARGO_PKG_VERSION")))
        // A moved or renamed repository answers with a redirect to where it is now.
        .follow()
        .timeout(20)
}

#[derive(Default)]
struct Provided(Option<Arc<dyn Team>>);

impl Global for Provided {}

/// Offers what searches the hosts (the hosts' feature's `install`).
pub fn provide(cx: &mut App, team: Arc<dyn Team>) {
    cx.default_global::<Provided>().0 = Some(team);
}

/// What searches the hosts; none when no feature offered it.
pub fn get(cx: &App) -> Option<Arc<dyn Team>> {
    cx.try_global::<Provided>().and_then(|p| p.0.clone())
}
