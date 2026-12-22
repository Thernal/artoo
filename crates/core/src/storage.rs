//! What Artoo remembers between runs, as small text files in its application support directory:
//! recently opened repositories, pane sizes and how diffs are shown.

use std::path::{Path, PathBuf};

const RECENT_LIMIT: usize = 10;

fn file(name: &str) -> Option<PathBuf> {
    Some(crate::platform::data_dir()?.join(name))
}

/// A snapshot run: it draws a state, which must not become the user's remembered state or files.
pub fn snapshot_run() -> bool {
    cfg!(feature = "snapshot") && std::env::var_os("ARTOO_SNAPSHOT").is_some()
}

/// Writes `body` to `name`; failures only cost what would have been remembered.
pub fn save(name: &str, body: String) {
    if snapshot_run() {
        return;
    }
    // Nor may a test.
    if crate::platform::sandboxed() {
        return;
    }
    if let Some(file) = file(name)
        && let Some(dir) = file.parent()
        && std::fs::create_dir_all(dir).is_ok()
    {
        let _ = std::fs::write(file, body);
    }
}

/// Writes `body` to `name` readable by its owner alone (a list of requests or notices is the project's private
/// word); the same silent failure as `save`. Written beside and renamed into place, so a cut-short write never
/// leaves half a file.
pub fn save_private(name: &str, body: String) {
    if snapshot_run() || crate::platform::sandboxed() {
        return;
    }
    if let Some(file) = file(name) {
        write_private(&file, &body);
    }
}

fn write_private(file: &Path, body: &str) {
    let Some(dir) = file.parent() else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let part = file.with_extension("part");
    let wrote = {
        use std::io::Write;
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        open.open(&part)
            .and_then(|mut f| f.write_all(body.as_bytes()))
    };
    if wrote.is_ok() {
        let _ = std::fs::rename(&part, file);
    } else {
        let _ = std::fs::remove_file(&part);
    }
}

pub fn read(name: &str) -> String {
    file(name)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default()
}

/// How the side panel's sections were left folded, each kept by the feature whose section it is.
pub const PANEL: &str = "panel.txt";

/// The names the reviewer gave to open pages under a space (`Rename…`), one `key<TAB>name` line each.
pub const NAMES: &str = "names.txt";

/// The page names kept, by page key (`name_key`).
pub fn load_names() -> std::collections::BTreeMap<String, String> {
    parse_names(&read(NAMES))
}

/// Keeps `names`.
pub fn save_names(names: &std::collections::BTreeMap<String, String>) {
    save(NAMES, names_text(names));
}

fn parse_names(text: &str) -> std::collections::BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(k, v)| !k.is_empty() && !v.trim().is_empty())
        .map(|(k, v)| (k.to_owned(), v.trim().to_owned()))
        .collect()
}

fn names_text(names: &std::collections::BTreeMap<String, String>) -> String {
    names.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect()
}

/// A page's key among the names: its project's folder and its route, so the same request of two projects keeps
/// two names.
pub fn name_key(root: &Path, route: &str) -> String {
    format!("{}|{route}", root.display())
}

/// The tab's panes (`Layout`); it kept the side panel's folds before `PANEL` did.
pub const LAYOUT: &str = "layout.txt";

/// Value `key` of `name`'s `key=value` lines. One `name` does not have yet is taken from `was`, the file that
/// kept it before, and kept in `name` from now on.
pub fn value(name: &str, key: &str, was: &str) -> Option<String> {
    let found = |text: &str| {
        pairs(text)
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_owned())
    };
    if let Some(value) = found(&read(name)) {
        return Some(value);
    }
    let value = found(&read(was))?;
    set_value(name, key, &value);
    Some(value)
}

/// `key` set to `value` among `name`'s `key=value` lines, the others kept.
pub fn set_value(name: &str, key: &str, value: &str) {
    save(name, with_value(&read(name), key, value));
}

fn with_value(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key))
        .map(str::to_owned)
        .collect();
    lines.push(format!("{key}={value}"));
    lines.join("\n") + "\n"
}

/// Recently opened repositories that still exist, newest first.
pub fn recent() -> Vec<PathBuf> {
    recent_opened().into_iter().map(|(path, _)| path).collect()
}

/// `recent`, each with when it was last opened (Unix seconds; none for one kept before the time was, a line without
/// its tab).
pub fn recent_opened() -> Vec<(PathBuf, Option<i64>)> {
    read("recent.txt")
        .lines()
        .map(|line| match line.split_once('\t') {
            Some((path, at)) => (PathBuf::from(path), at.parse().ok()),
            None => (PathBuf::from(line), None),
        })
        .filter(|(p, _)| p.is_dir())
        .collect()
}

/// The tabs open when the window last changed, and which one was in front.
pub fn session() -> (Vec<PathBuf>, usize) {
    let text = read("session.txt");
    let mut lines = text.lines();
    let active = lines.next().and_then(|l| l.parse().ok()).unwrap_or(0);
    let tabs: Vec<PathBuf> = lines.map(PathBuf::from).filter(|p| p.is_dir()).collect();
    (tabs, active)
}

/// Keeps the open tabs (repository roots, in order) and the one in front.
pub fn save_session(tabs: &[PathBuf], active: usize) {
    let mut body = format!("{active}\n");
    for t in tabs {
        body.push_str(&format!("{}\n", t.display()));
    }
    save("session.txt", body);
}

/// Moves `path` to the front of the recent list, opened now, and saves it.
pub fn remember(path: &Path) -> Vec<(PathBuf, Option<i64>)> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let mut list = recent_opened();
    list.retain(|(p, _)| p != path);
    list.insert(0, (path.to_path_buf(), Some(now)));
    list.truncate(RECENT_LIMIT);
    let body: Vec<String> = (list.iter())
        .map(|(p, at)| match at {
            Some(at) => format!("{}\t{at}", p.display()),
            None => p.display().to_string(),
        })
        .collect();
    save("recent.txt", body.join("\n") + "\n");
    list
}

/// Whether background fetch is on for this repository: on unless turned off for it
/// (`fetch-off.txt`). Until 1.0.1 it was off until turned on (`fetch.txt`, no longer read).
pub fn fetch_enabled(root: &Path) -> bool {
    let want = root.display().to_string();
    !read("fetch-off.txt").lines().any(|l| l == want)
}

pub fn set_fetch_enabled(root: &Path, on: bool) {
    let body = turned_off(&read("fetch-off.txt"), &root.display().to_string(), !on);
    save("fetch-off.txt", body);
}

/// The repositories fetch is off for, `want` listed or not.
fn turned_off(list: &str, want: &str, off: bool) -> String {
    let mut lines: Vec<&str> = list
        .lines()
        .filter(|l| !l.is_empty() && *l != want)
        .collect();
    if off {
        lines.push(want);
    }
    lines.join("\n") + "\n"
}

/// Pane sizes in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Width of the branches/versions/commits column.
    pub sidebar: f32,
    /// Height of the branch list.
    pub branches: f32,
    /// The side panel is shown (⌘J) in a space never toggled. Its sections' folds are their features' (`panel.txt`).
    pub show_sidebar: bool,
    /// Each space's own ⌘J, by its name, once toggled there (the owner, 2026-12-03: kept per space).
    pub side: std::collections::BTreeMap<String, bool>,
    /// The menu of spaces is folded to icons.
    pub fold_places: bool,
    /// The menu's Open lists its pages in the order they were opened, not under their places (Design round 67, A2):
    /// Design's way, so the first; kept as `opens_as_opened`, the older `opens_flat` (false by default) forgotten.
    pub opens_flat: bool,
    /// A hover on the folded menu opens it whole over the page, rather than naming the glyph (Design round 67, B2).
    pub peek_menu: bool,
    /// Its width open, its edge dragged (#186).
    pub menu: f32,
    /// The tool window open on the right (`discussions`, `agents`, `notifications`), empty for none.
    pub tool: String,
    /// Its width.
    pub tool_width: f32,
    /// The width of the Inbox's list beside its thread (Design round 73: 500).
    pub list: f32,
    /// The width of a list of a space the tab does not own beside its page (Plugins'; Design round 74: 600).
    pub feature_list: f32,
    /// The width of Branches' and Merge requests' preview beside their list, which takes the rest (Design round 72).
    pub preview: f32,
    /// The menu's spaces in the order dragged to, by name (`inbox,code,branches,requests`);
    /// empty, the first order.
    pub spaces: String,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            // The Design's `.cside`: 264 with its edge.
            sidebar: 264.,
            branches: 180.,
            show_sidebar: true,
            side: Default::default(),
            fold_places: false,
            opens_flat: true,
            peek_menu: false,
            // The Design's 228 with the window's 8 before it.
            menu: 220.,
            tool: String::new(),
            tool_width: 340.,
            list: 500.,
            feature_list: 600.,
            preview: 460.,
            spaces: String::new(),
        }
    }
}

/// The spaces whose side panel starts hidden, the menu listing what it holds: Terminal's list of terminals (its design,
/// round 42: "hidden, the menu is the list"; the owner, 2026-12-03: the terminal as wide as the design draws it).
const SIDE_HIDDEN_FIRST: &[&str] = &["terminal"];

impl Layout {
    /// Whether the side panel is shown in space `space`: as ⌘J left it there, else as the app's, but hidden at first
    /// where the menu lists what it would (`SIDE_HIDDEN_FIRST`).
    pub fn side_in(&self, space: &str) -> bool {
        (self.side.get(space).copied())
            .unwrap_or(self.show_sidebar && !SIDE_HIDDEN_FIRST.contains(&space))
    }

    pub fn load() -> Self {
        Self::parse(&read(LAYOUT))
    }

    pub fn save(&self) {
        save(LAYOUT, self.to_string());
    }

    fn parse(text: &str) -> Self {
        let mut layout = Self::default();
        for (key, value) in pairs(text) {
            match key {
                "show_sidebar" => layout.show_sidebar = value != "false",
                "side" => {
                    layout.side = (value.split(',').filter_map(|p| p.split_once(':')))
                        .map(|(space, on)| (space.to_owned(), on != "false"))
                        .collect();
                }
                "fold_places" => layout.fold_places = value == "true",
                "opens_as_opened" => layout.opens_flat = value != "false",
                "peek_menu" => layout.peek_menu = value == "true",
                "tool" => layout.tool = value.to_owned(),
                "spaces" => layout.spaces = value.to_owned(),
                // Before the tool windows: the comments drawer, now Discussions.
                "comments_open" if value == "true" => layout.tool = "discussions".to_owned(),
                _ => {}
            }
            let Ok(value) = value.parse::<f32>() else {
                continue;
            };
            match key {
                "sidebar" => layout.sidebar = value,
                "branches" => layout.branches = value,
                "menu" => layout.menu = value,
                // 320 was the width nobody had dragged, until 2026-12-20: it is today's.
                "tool_width" if value == 320. => {}
                "tool_width" => layout.tool_width = value,
                "list" => layout.list = value,
                "feature_list" => layout.feature_list = value,
                "preview" => layout.preview = value,
                _ => {}
            }
        }
        layout
    }
}

impl std::fmt::Display for Layout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "sidebar={}", self.sidebar)?;
        writeln!(f, "branches={}", self.branches)?;
        writeln!(f, "show_sidebar={}", self.show_sidebar)?;
        let side: Vec<String> = (self.side.iter())
            .map(|(space, on)| format!("{space}:{on}"))
            .collect();
        writeln!(f, "side={}", side.join(","))?;
        writeln!(f, "fold_places={}", self.fold_places)?;
        writeln!(f, "opens_as_opened={}", self.opens_flat)?;
        writeln!(f, "peek_menu={}", self.peek_menu)?;
        writeln!(f, "menu={}", self.menu)?;
        writeln!(f, "tool={}", self.tool)?;
        writeln!(f, "tool_width={}", self.tool_width)?;
        writeln!(f, "list={}", self.list)?;
        writeln!(f, "feature_list={}", self.feature_list)?;
        writeln!(f, "preview={}", self.preview)?;
        writeln!(f, "spaces={}", self.spaces)
    }
}

/// What a diff marks inside its changed lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffMode {
    /// git's line diff: whole lines.
    Lines,
    /// The line diff, plus the words that changed inside a changed line.
    #[default]
    Words,
    /// difftastic's syntax-aware alignment and token marks.
    Structural,
}

impl DiffMode {
    pub const ALL: [DiffMode; 3] = [DiffMode::Lines, DiffMode::Words, DiffMode::Structural];

    pub fn label(self) -> &'static str {
        match self {
            DiffMode::Lines => "Lines",
            DiffMode::Words => "Words",
            DiffMode::Structural => "Structural",
        }
    }

    /// The next mode, wrapping around.
    pub fn next(self) -> Self {
        match self {
            DiffMode::Lines => DiffMode::Words,
            DiffMode::Words => DiffMode::Structural,
            DiffMode::Structural => DiffMode::Lines,
        }
    }

    fn key(self) -> &'static str {
        match self {
            DiffMode::Lines => "lines",
            DiffMode::Words => "words",
            DiffMode::Structural => "structural",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// How a changed word is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkStyle {
    #[default]
    Tinted,
    Underlined,
}

impl MarkStyle {
    pub const ALL: [MarkStyle; 2] = [MarkStyle::Tinted, MarkStyle::Underlined];

    pub fn label(self) -> &'static str {
        match self {
            MarkStyle::Tinted => "Tinted",
            MarkStyle::Underlined => "Underlined",
        }
    }

    fn key(self) -> &'static str {
        match self {
            MarkStyle::Tinted => "tinted",
            MarkStyle::Underlined => "underlined",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// How several open repositories are shown: Design's, the project at the menu's head (its mark, its name and ▾, a click
/// listing the window's projects, ⌃ + scroll stepping through them), the window's header its path; or a rail of
/// projects on the left (redesign round 2); or tabs in the title bar. Kept as `projects_shown`: the older `projects`
/// (the rail by default) is forgotten, Design's head being first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Projects {
    #[default]
    Menu,
    Rail,
    Tabs,
}

impl Projects {
    pub const ALL: [Projects; 3] = [Projects::Menu, Projects::Rail, Projects::Tabs];

    pub fn label(self) -> &'static str {
        match self {
            Projects::Menu => "In the menu",
            Projects::Rail => "Rail",
            Projects::Tabs => "Tabs",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Projects::Menu => "menu",
            Projects::Rail => "rail",
            Projects::Tabs => "tabs",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }
}

/// Where a repository opened while another is open goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenIn {
    #[default]
    Ask,
    ThisTab,
    NewTab,
}

impl OpenIn {
    pub const ALL: [OpenIn; 3] = [OpenIn::Ask, OpenIn::ThisTab, OpenIn::NewTab];

    pub fn label(self) -> &'static str {
        match self {
            OpenIn::Ask => "Ask",
            OpenIn::ThisTab => "This tab",
            OpenIn::NewTab => "New tab",
        }
    }

    fn key(self) -> &'static str {
        match self {
            OpenIn::Ask => "ask",
            OpenIn::ThisTab => "this-tab",
            OpenIn::NewTab => "new-tab",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.key() == key)
    }
}

/// Preferences from the Settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The editor files open in, by its key (`crate::editor::Editor::key`); `None`, or a key no editor has, takes
    /// the first one installed.
    pub editor: Option<String>,
    /// How changed words are drawn, in Words and Structural modes.
    pub mark_style: MarkStyle,
    /// The mode a diff opens in.
    pub default_mode: DiffMode,
    /// Re-read the repository when something outside the app changes it.
    pub auto_refresh: bool,
    /// With all files in one scroll, a file scrolled past is marked reviewed.
    pub auto_reviewed: bool,
    /// The size of the code in a diff, in percent of the normal size (⌘+ ⌘− ⌘0).
    pub zoom: u16,
    /// The size of the whole interface, in percent (⌘+ ⌘− ⌘0).
    pub ui_zoom: u16,
    /// Comments are drawn as formatted markdown, not as the text written (⌥M).
    pub rich_comments: bool,
    /// The keyboard card was shown at a first launch; it is not shown at launch again.
    pub keys_seen: bool,
    /// Where a repository opened while another is open goes.
    pub open_in: OpenIn,
    /// What the "this tab / new tab" question offers first: the last answer.
    pub last_new_tab: bool,
    /// How several open repositories are shown.
    pub projects: Projects,
    /// Flat panes (hairlines, no gaps) instead of islands.
    pub flat: bool,
    /// Panels, menus and folds move instead of jumping (#56).
    pub animations: bool,
    /// Ask GitHub whether a newer Artoo is out (#135).
    pub check_updates: bool,
    /// What the Inbox and the agents bring while Artoo is not in front goes to the system's
    /// notifications too (#26).
    pub system_notifications: bool,
    /// The Dock's icon counts the Inbox's unread (#196).
    pub dock_count: bool,
    /// The title bar's items hidden from their right click, by id (#205).
    pub hidden_bar: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor: None,
            mark_style: MarkStyle::default(),
            default_mode: DiffMode::default(),
            auto_refresh: true,
            auto_reviewed: false,
            zoom: 100,
            ui_zoom: 100,
            rich_comments: true,
            keys_seen: false,
            open_in: OpenIn::Ask,
            last_new_tab: false,
            projects: Projects::Menu,
            // Flat panes for someone new (the owner, 2026-12-22); a snapshot keeps The Design's islands, so its
            // pictures compare with The Design's — a scene of someone new asks for theirs (`ARTOO_SNAPSHOT_FLAT`).
            flat: !snapshot_run() || std::env::var_os("ARTOO_SNAPSHOT_FLAT").is_some(),
            animations: true,
            check_updates: true,
            system_notifications: false,
            dock_count: true,
            hidden_bar: Vec::new(),
        }
    }
}

impl Settings {
    pub const ZOOM_MIN: u16 = 60;
    pub const ZOOM_MAX: u16 = 250;
    pub const ZOOM_STEP: u16 = 10;

    pub fn load() -> Self {
        Self::parse(&read("settings.txt"))
    }

    pub fn save(&self) {
        save("settings.txt", self.to_string());
    }

    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for (key, value) in pairs(text) {
            match key {
                "mark_style" => {
                    settings.mark_style = MarkStyle::from_key(value).unwrap_or_default()
                }
                "default_mode" => {
                    settings.default_mode = DiffMode::from_key(value).unwrap_or_default()
                }
                "auto_refresh" => settings.auto_refresh = value != "false",
                "auto_reviewed" => settings.auto_reviewed = value == "true",
                "rich_comments" => settings.rich_comments = value != "false",
                "keys_seen" => settings.keys_seen = value == "true",
                "open_in" => settings.open_in = OpenIn::from_key(value).unwrap_or_default(),
                "last_new_tab" => settings.last_new_tab = value == "true",
                "projects_shown" => {
                    settings.projects = Projects::from_key(value).unwrap_or_default()
                }
                "flat" => settings.flat = value == "true",
                "animations" => settings.animations = value != "false",
                "check_updates" => settings.check_updates = value != "false",
                "system_notifications" => settings.system_notifications = value == "true",
                "dock_count" => settings.dock_count = value != "false",
                "ui_zoom" => {
                    settings.ui_zoom = value.parse().map_or(100, |z: u16| {
                        z.clamp(Settings::ZOOM_MIN, Settings::ZOOM_MAX)
                    })
                }
                "zoom" => {
                    settings.zoom = value.parse().map_or(100, |z: u16| {
                        z.clamp(Settings::ZOOM_MIN, Settings::ZOOM_MAX)
                    })
                }
                "editor" => settings.editor = Some(value.to_owned()).filter(|v| !v.is_empty()),
                "hidden_bar" => {
                    settings.hidden_bar = (value.split(','))
                        .filter(|v| !v.is_empty())
                        .map(str::to_owned)
                        .collect()
                }
                _ => {}
            }
        }
        settings
    }
}

impl std::fmt::Display for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "mark_style={}", self.mark_style.key())?;
        writeln!(f, "default_mode={}", self.default_mode.key())?;
        writeln!(f, "auto_refresh={}", self.auto_refresh)?;
        if !self.hidden_bar.is_empty() {
            writeln!(f, "hidden_bar={}", self.hidden_bar.join(","))?;
        }
        writeln!(f, "auto_reviewed={}", self.auto_reviewed)?;
        writeln!(f, "rich_comments={}", self.rich_comments)?;
        writeln!(f, "keys_seen={}", self.keys_seen)?;
        writeln!(f, "open_in={}", self.open_in.key())?;
        writeln!(f, "last_new_tab={}", self.last_new_tab)?;
        writeln!(f, "projects_shown={}", self.projects.key())?;
        writeln!(f, "flat={}", self.flat)?;
        writeln!(f, "animations={}", self.animations)?;
        writeln!(f, "check_updates={}", self.check_updates)?;
        writeln!(f, "system_notifications={}", self.system_notifications)?;
        writeln!(f, "dock_count={}", self.dock_count)?;
        writeln!(f, "zoom={}", self.zoom)?;
        writeln!(f, "ui_zoom={}", self.ui_zoom)?;
        if let Some(editor) = &self.editor {
            writeln!(f, "editor={editor}")?;
        }
        Ok(())
    }
}

/// How a diff is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewOptions {
    /// One column with removals above additions, instead of side by side.
    pub unified: bool,
    /// What is marked inside changed lines. Starts as the default mode; not remembered.
    pub mode: DiffMode,
    /// Long lines wrap instead of scrolling horizontally.
    pub wrap: bool,
    /// Every unchanged line, instead of three around each change.
    pub full_context: bool,
    /// Whitespace-only changes count as unchanged.
    pub ignore_whitespace: bool,
    /// Changed files as a flat list instead of a folder tree.
    pub list_files: bool,
    /// One file at a time instead of every file of the diff in one scroll.
    pub one_file: bool,
    /// With every file in one scroll, a file marked reviewed folds to its header.
    pub fold_reviewed: bool,
}

impl ViewOptions {
    pub fn load(settings: &Settings) -> Self {
        let mut options = Self::parse(&read("view.txt"));
        options.mode = settings.default_mode;
        options
    }

    pub fn save(&self) {
        save("view.txt", self.to_string());
    }

    fn parse(text: &str) -> Self {
        let mut options = Self::default();
        for (key, value) in pairs(text) {
            let value = value == "true";
            match key {
                "unified" => options.unified = value,
                "wrap" => options.wrap = value,
                "full_context" => options.full_context = value,
                "ignore_whitespace" => options.ignore_whitespace = value,
                "list_files" => options.list_files = value,
                "one_file" => options.one_file = value,
                "fold_reviewed" => options.fold_reviewed = value,
                _ => {}
            }
        }
        options
    }
}

impl std::fmt::Display for ViewOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "unified={}", self.unified)?;
        writeln!(f, "wrap={}", self.wrap)?;
        writeln!(f, "full_context={}", self.full_context)?;
        writeln!(f, "ignore_whitespace={}", self.ignore_whitespace)?;
        writeln!(f, "list_files={}", self.list_files)?;
        writeln!(f, "one_file={}", self.one_file)?;
        writeln!(f, "fold_reviewed={}", self.fold_reviewed)
    }
}

/// `key=value` lines; anything else is skipped.
fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn a_private_file_is_the_owners_alone_and_leaves_no_part() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("kept.json");
        super::write_private(&file, "one");
        super::write_private(&file, "two");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(!dir.path().join("kept.part").exists());
    }

    #[test]
    fn page_names_are_kept_one_per_line_and_a_blank_one_is_none() {
        let mut names = std::collections::BTreeMap::new();
        names.insert(
            super::name_key(std::path::Path::new("/p"), "requests.request{\"n\":398}"),
            "Login fix".to_owned(),
        );
        assert_eq!(super::parse_names(&super::names_text(&names)), names);
        assert!(super::parse_names("/p|x\t  \n").is_empty());
    }

    use super::*;

    #[test]
    fn fetch_is_on_until_turned_off_for_a_repository() {
        let off = turned_off("", "/p/app", true);
        assert_eq!(off, "/p/app\n");
        assert_eq!(turned_off(&off, "/p/web", true), "/p/app\n/p/web\n");
        assert_eq!(turned_off(&off, "/p/app", false), "\n");
        assert_eq!(turned_off(&off, "/p/app", true), "/p/app\n");
    }

    #[test]
    fn settings_round_trip_and_default_to_the_designed_choices() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::default().default_mode, DiffMode::Words);
        assert_eq!(Settings::default().mark_style, MarkStyle::Tinted);
        assert!(Settings::default().rich_comments);
        let settings = Settings {
            editor: Some("zed".to_owned()),
            mark_style: MarkStyle::Underlined,
            default_mode: DiffMode::Structural,
            auto_refresh: false,
            auto_reviewed: true,
            zoom: 130,
            ui_zoom: 120,
            rich_comments: false,
            keys_seen: true,
            open_in: OpenIn::NewTab,
            last_new_tab: true,
            projects: Projects::Tabs,
            flat: true,
            animations: false,
            check_updates: false,
            system_notifications: true,
            dock_count: false,
            hidden_bar: vec!["updates".to_owned(), "jira".to_owned()],
        };
        assert_eq!(Settings::parse(&settings.to_string()), settings);
    }

    #[test]
    fn the_older_projects_choice_and_a_fold_option_are_forgotten() {
        let settings = Settings::parse("projects=rail\nfold_generated=false\n");
        assert_eq!(settings.projects, Projects::Menu);
        assert!(!settings.to_string().contains("fold_generated"));
        assert_eq!(
            Settings::parse("projects_shown=rail\n").projects,
            Projects::Rail
        );
    }

    #[test]
    fn a_value_is_set_among_the_others() {
        assert_eq!(with_value("", "a", "1"), "a=1\n");
        assert_eq!(with_value("a=1\nb=2\n", "a", "3"), "b=2\na=3\n");
    }

    #[test]
    fn layout_round_trips_and_ignores_junk() {
        let layout = Layout {
            sidebar: 400.,
            branches: 120.,
            show_sidebar: false,
            side: [("code".to_owned(), true), ("inbox".to_owned(), false)].into(),
            fold_places: true,
            opens_flat: true,
            peek_menu: true,
            menu: 300.,
            tool: "agents".into(),
            tool_width: 300.,
            list: 380.,
            feature_list: 640.,
            preview: 420.,
            spaces: "code,inbox".into(),
        };
        assert_eq!(Layout::parse(&layout.to_string()), layout);
        assert_eq!(Layout::parse("comments_open=true\n").tool, "discussions");
        assert_eq!(
            Layout::parse("files=abc\nnope\nwidth=3\n"),
            Layout::default()
        );
    }

    #[test]
    fn the_terminals_list_starts_hidden_and_keeps_what_cmd_j_left() {
        let mut layout = Layout::default();
        assert!(layout.side_in("code"));
        assert!(!layout.side_in("terminal"));
        layout.side.insert("terminal".into(), true);
        assert!(layout.side_in("terminal"));
    }
}
