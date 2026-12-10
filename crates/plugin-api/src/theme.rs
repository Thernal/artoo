//! A theme plugin (#275): a theme someone shares on GitHub, installed from the plugins' page like any plugin. It is
//! theme files alone — nothing built, nothing run — so one asset serves every Artoo and every system:
//!
//! - its repository carries the topic `artoo-plugin`, as every plugin's, and is laid out as the plugin is: `plugin.json`
//!   (`MANIFEST`) and the folder `themes/` (`FOLDER`), a `.json` file each, of the contract a person's own `themes/`
//!   file fills (the 101 colour tokens of Design's `tokens.css`, `extends`, `window`, `code`, `shadows`, `identity`);
//! - a release attaches `<id>-theme.zip` (`ASSET`): the same two at its top.
//!
//! `plugin.json` is its stamp, as a library's is: `{"id": "nord", "name": "Nord", "version": "1.2.0",
//! "repository": "https://github.com/<owner>/<repo>"}`. The id names its folder and the asset; the repository is where
//! its updates come from. Installed, its themes are listed under its name in Settings → Appearance; while it is written,
//! its repository's folder added to the plugins' local list is the plugin.

/// The end of a theme plugin's release asset: `<id>-theme.zip`.
pub const ASSET: &str = "-theme.zip";

/// Its stamp, at the top of its folder and of its asset.
pub const MANIFEST: &str = "plugin.json";

/// The folder of its themes, a `.json` file each.
pub const FOLDER: &str = "themes";

/// The most themes one plugin brings, and the largest theme file read.
pub const MOST_THEMES: usize = 64;
pub const MOST_BYTES: u64 = 256 * 1024;
