//! Customize the bar (Design round 67, D1 and D3): a merge request's bar for each of its states — Open, Draft,
//! Merged, Closed — what it holds and in what order. A sheet from under the page's header holds the state's palette,
//! only what can happen in that state (nothing greyed, no impossible state), and its default set; each is dragged into
//! the bar, and out of it. While the sheet is open the bar is the state picked there, edited in place; Done gives the
//! request its own state's bar again. An action taken out of the bar is still in `⋯`. Kept in `bar.txt`.

use super::Workspace;
use artoo_shell_api::MenuItem;
use artoo_shell_api::bar::BarAction;
use artoo_ui_kit::{icons, px, theme};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Render, SharedString, Window, div, prelude::*,
};
use std::collections::BTreeMap;

/// The file the bars are kept in.
const FILE: &str = "bar.txt";

/// A merge request's state, as its bar is set for it (D3).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum BarState {
    Open,
    Draft,
    Merged,
    Closed,
}

impl BarState {
    pub const ALL: [BarState; 4] = [
        BarState::Open,
        BarState::Draft,
        BarState::Merged,
        BarState::Closed,
    ];

    fn key(self) -> &'static str {
        match self {
            BarState::Open => "open",
            BarState::Draft => "draft",
            BarState::Merged => "merged",
            BarState::Closed => "closed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BarState::Open => "Open",
            BarState::Draft => "Draft",
            BarState::Merged => "Merged",
            BarState::Closed => "Closed",
        }
    }
}

/// What a merge request's bar can hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Submit,
    Approve,
    Merge,
    /// A merged request's (Design round 46, M4): a branch that undoes it, or makes it again on another.
    Revert,
    CherryPick,
    AskAgent,
    CopyLink,
    OpenHost,
    Refresh,
    MarkViewed,
    Separator,
    Space,
}

impl Tool {
    const ALL: [Tool; 12] = [
        Tool::Submit,
        Tool::Approve,
        Tool::Merge,
        Tool::Revert,
        Tool::CherryPick,
        Tool::AskAgent,
        Tool::CopyLink,
        Tool::OpenHost,
        Tool::Refresh,
        Tool::MarkViewed,
        Tool::Separator,
        Tool::Space,
    ];

    /// Its id in `bar.txt`, the page's action's own where it has one (`BarAction::id`).
    pub fn id(self) -> &'static str {
        match self {
            Tool::Submit => "submit",
            Tool::Approve => "approval",
            Tool::Merge => "merge",
            Tool::Revert => "revert",
            Tool::CherryPick => "cherry-pick",
            Tool::AskAgent => "ask-agent",
            Tool::CopyLink => "copy-link",
            Tool::OpenHost => "host",
            Tool::Refresh => "refresh",
            Tool::MarkViewed => "viewed",
            Tool::Separator => "separator",
            Tool::Space => "space",
        }
    }

    fn from_id(id: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::Submit => "Submit review",
            Tool::Approve => "Approve",
            Tool::Merge => "Merge",
            Tool::Revert => "Revert",
            Tool::CherryPick => "Cherry-pick…",
            Tool::AskAgent => "Ask the agent",
            Tool::CopyLink => "Copy link",
            Tool::OpenHost => "Open on the host",
            Tool::Refresh => "Refresh",
            Tool::MarkViewed => "Mark all viewed",
            Tool::Separator => "Separator",
            Tool::Space => "Space",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Tool::Submit => "send",
            Tool::Approve => "check",
            Tool::Merge => "merge",
            Tool::Revert => "rotate-ccw",
            Tool::CherryPick => "commit",
            Tool::AskAgent => "bot",
            Tool::CopyLink => "link",
            Tool::OpenHost => "external",
            Tool::Refresh => "refresh",
            Tool::MarkViewed => "list-checks",
            // Drawn as a line and a dashed box in the palette; their names exist for a glyph's sake.
            Tool::Separator => "minus",
            Tool::Space => "arrow-left-right",
        }
    }

    /// Its button's id in the bar: each but a separator and a space is there once.
    fn button_id(self) -> &'static str {
        match self {
            Tool::Submit => "bar-tool-submit",
            Tool::Approve => "bar-tool-approve",
            Tool::Merge => "bar-tool-merge",
            Tool::Revert => "bar-tool-revert",
            Tool::CherryPick => "bar-tool-cherry-pick",
            Tool::AskAgent => "bar-tool-ask-agent",
            Tool::CopyLink => "bar-tool-copy-link",
            Tool::OpenHost => "bar-tool-host",
            Tool::Refresh => "bar-tool-refresh",
            Tool::MarkViewed => "bar-tool-viewed",
            Tool::Separator | Tool::Space => "bar-tool-gap",
        }
    }

    /// Whether the bar may hold it more than once.
    fn repeats(self) -> bool {
        matches!(self, Tool::Separator | Tool::Space)
    }
}

/// What each state's bar can hold: what can happen in it, nothing greyed (D3).
pub fn palette(state: BarState) -> Vec<Tool> {
    use Tool::*;
    match state {
        BarState::Open | BarState::Draft => vec![
            Submit, Approve, Merge, AskAgent, CopyLink, OpenHost, Refresh, MarkViewed, Separator,
            Space,
        ],
        BarState::Merged => vec![
            Revert, CherryPick, AskAgent, CopyLink, OpenHost, Refresh, MarkViewed, Separator, Space,
        ],
        BarState::Closed => vec![
            Submit, AskAgent, CopyLink, OpenHost, Refresh, MarkViewed, Separator, Space,
        ],
    }
}

/// The bar each state has until it is customized: what the page drew before.
pub fn default_bar(state: BarState) -> Vec<Tool> {
    match state {
        BarState::Open | BarState::Draft => vec![Tool::Submit, Tool::Approve, Tool::Merge],
        // Design's merged bar (round 46, M4): the host's page is in `⋯`.
        BarState::Merged => vec![Tool::Revert, Tool::CherryPick],
        BarState::Closed => vec![Tool::Submit, Tool::OpenHost],
    }
}

/// How the bar's own buttons show (Show).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Show {
    #[default]
    Both,
    Icon,
    Text,
}

impl Show {
    const ALL: [Show; 3] = [Show::Both, Show::Icon, Show::Text];

    fn key(self) -> &'static str {
        match self {
            Show::Both => "both",
            Show::Icon => "icon",
            Show::Text => "text",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Show::Both => "Icon and text",
            Show::Icon => "Icon only",
            Show::Text => "Text only",
        }
    }
}

/// The bars set, kept in `bar.txt`: `request.open=submit,approval,merge`, `show=icon`. A state not set has its
/// default.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Bars {
    set: BTreeMap<BarState, Vec<Tool>>,
    pub show: Show,
}

impl Bars {
    pub fn load() -> Self {
        Self::parse(&artoo_core::storage::read(FILE))
    }

    fn save(&self) {
        artoo_core::storage::save(FILE, self.to_string());
    }

    fn parse(text: &str) -> Self {
        let mut bars = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            if key == "show" {
                bars.show = Show::ALL
                    .into_iter()
                    .find(|s| s.key() == value)
                    .unwrap_or_default();
                continue;
            }
            let Some(state) = (key.strip_prefix("request."))
                .and_then(|k| BarState::ALL.into_iter().find(|s| s.key() == k))
            else {
                continue;
            };
            // What its palette cannot hold, or holds once, is dropped: no impossible state.
            let can = palette(state);
            let mut tools: Vec<Tool> = Vec::new();
            for tool in value.split(',').filter_map(|id| Tool::from_id(id.trim())) {
                if can.contains(&tool) && (tool.repeats() || !tools.contains(&tool)) {
                    tools.push(tool);
                }
            }
            bars.set.insert(state, tools);
        }
        bars
    }

    /// State `state`'s bar.
    pub fn of(&self, state: BarState) -> Vec<Tool> {
        self.set
            .get(&state)
            .cloned()
            .unwrap_or_else(|| default_bar(state))
    }

    /// State `state`'s bar set to `tools`; its default, it is no longer kept.
    fn put(&mut self, state: BarState, tools: Vec<Tool>) {
        if tools == default_bar(state) {
            self.set.remove(&state);
        } else {
            self.set.insert(state, tools);
        }
    }
}

impl std::fmt::Display for Bars {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (state, tools) in &self.set {
            let ids: Vec<&str> = tools.iter().map(|t| t.id()).collect();
            writeln!(f, "request.{}={}", state.key(), ids.join(","))?;
        }
        if self.show != Show::Both {
            writeln!(f, "show={}", self.show.key())?;
        }
        Ok(())
    }
}

/// A tool dragged: from the palette (`from` none) or from its place in the bar.
#[derive(Clone)]
pub struct DragTool {
    tool: Tool,
    from: Option<usize>,
}

impl Render for DragTool {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tile_glyph(self.tool, true)
    }
}

/// The default set dragged back onto the bar.
#[derive(Clone)]
pub struct DragDefault(BarState);

impl Render for DragDefault {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .h(px(artoo_ui_kit::height::ROW))
            .flex()
            .items_center()
            .rounded(px(6.))
            .bg(theme::floating())
            .border_1()
            .border_color(theme::float_ring())
            .text_size(px(12.))
            .text_color(theme::text())
            .child(format!("{}'s default set", self.0.label()))
    }
}

/// A tool's glyph in its 30 × 24 box, a separator's and a space's dashed (Design's palette).
fn tile_glyph(tool: Tool, lifted: bool) -> gpui::Div {
    let dashed = matches!(tool, Tool::Separator | Tool::Space);
    div()
        .flex_none()
        .w(px(30.))
        .h(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .map(|d| match dashed {
            true => d.border_dashed().border_color(theme::faint()),
            false => d.border_color(theme::island_border()),
        })
        .bg(if lifted {
            theme::floating()
        } else {
            theme::chip()
        })
        .text_color(theme::muted())
        .child(match tool {
            Tool::Separator => div().w(px(1.)).h(px(12.)).bg(theme::faint()),
            _ => div().flex().child(icons::icon(tool.icon()).size(px(14.))),
        })
}

impl Workspace {
    /// The request on screen's state, as its bar is set for it.
    pub(super) fn request_bar_state(&self, cx: &App) -> Option<BarState> {
        let m = self.find_request(self.current_request(cx)?, cx)?;
        Some(match m.state {
            crate::mr::MrState::Merged => BarState::Merged,
            crate::mr::MrState::Closed => BarState::Closed,
            crate::mr::MrState::Opened if m.draft => BarState::Draft,
            crate::mr::MrState::Opened => BarState::Open,
        })
    }

    /// A merge request's bar as it is set (`bar.txt`): its facts first (how current it is, the pipeline, a merged
    /// one's state), then each tool set, in its order — the page's own action where it drew one, else a button of its
    /// own —; what is left out goes to `⋯`, and what is set leaves it. While the sheet is open, the state picked there,
    /// each tool dragged in place.
    pub(super) fn customize_bar(
        &self,
        actions: Vec<BarAction>,
        mut more: Vec<MenuItem>,
        cx: &mut Context<Self>,
    ) -> (Vec<BarAction>, Vec<MenuItem>) {
        let Some(own) = self.request_bar_state(cx) else {
            return (actions, more);
        };
        let edited = self.edited();
        let state = edited.as_ref().map_or(own, |(state, _)| *state);
        let editing = edited.is_some();
        // GitHub has no call for a cherry-pick: no Cherry-pick… there.
        let tools: Vec<Tool> = (self.bars.of(state).into_iter())
            .filter(|t| *t != Tool::CherryPick || self.cherry_picks())
            .collect();
        let ids: Vec<&str> = Tool::ALL.iter().map(|t| t.id()).collect();
        let (mut out, mut known): (Vec<BarAction>, Vec<BarAction>) =
            (actions.into_iter()).partition(|a| !ids.contains(&a.id));
        // The host's row and Copy link leave `⋯` while the bar holds them.
        let host_row = |m: &MenuItem| m.label.starts_with("Open in ");
        let link_row = |m: &MenuItem| m.label == "Copy link";
        if tools.contains(&Tool::OpenHost) {
            more.retain(|m| !host_row(m));
        }
        if tools.contains(&Tool::CopyLink) {
            more.retain(|m| !link_row(m));
        }
        for (n, tool) in tools.iter().copied().enumerate() {
            let own_action = known
                .iter()
                .position(|a| a.id == tool.id())
                .map(|at| known.remove(at));
            let action = match own_action {
                // Icon only: the page's own button as it is drawn narrow, its icon.
                Some(mut action) if !editing || state == own => {
                    if self.bars.show == Show::Icon
                        && let Some(short) = action.short.take()
                    {
                        action.element = short;
                    }
                    action
                }
                _ => self.tool_action(tool, n, editing, cx),
            };
            out.push(match editing {
                true => self.draggable(action, tool, n, cx),
                false => action,
            });
        }
        if editing {
            out.push(self.bar_end(tools.len(), cx));
        }
        // An action of the page not set: its row in `⋯`, where it is still reached.
        more.extend(known.into_iter().filter_map(|a| a.fold));
        (out, more)
    }

    /// What tool `tool` is called here: the host's name in Open in GitLab.
    fn tool_label(&self, tool: Tool) -> String {
        match (tool, self.web.as_ref()) {
            (Tool::OpenHost, Some(web)) => format!("Open in {}", web.name()),
            _ => tool.label().to_owned(),
        }
    }

    /// A tool's own button in the bar, as Show has it; inert while the bar is edited.
    fn tool_action(
        &self,
        tool: Tool,
        n: usize,
        editing: bool,
        cx: &mut Context<Self>,
    ) -> BarAction {
        let element = match tool {
            Tool::Separator => div()
                .id(SharedString::from(format!("bar-tool-gap-{n}")))
                .flex_none()
                .mx(px(4.))
                .w(px(1.))
                .h(px(16.))
                .bg(theme::island_border())
                .into_any_element(),
            Tool::Space => div()
                .id(SharedString::from(format!("bar-tool-gap-{n}")))
                .flex_none()
                .w(px(16.))
                .h(px(16.))
                .into_any_element(),
            _ => {
                let id = tool.button_id();
                let label = self.tool_label(tool);
                let button = match self.bars.show {
                    Show::Icon => super::bar::bar_icon(id, tool.icon(), label),
                    Show::Text => artoo_ui_kit::controls::bar_button(id, &label, "", false),
                    Show::Both => artoo_ui_kit::components::button(
                        id,
                        artoo_ui_kit::components::Kind::Outlined,
                        artoo_ui_kit::components::Size::Bar,
                    )
                    .gap(px(6.))
                    .child(
                        icons::icon(tool.icon())
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .child(label),
                };
                button
                    .when(!editing, |b| {
                        b.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.run_tool(tool, window, cx)
                        }))
                    })
                    .into_any_element()
            }
        };
        BarAction::new(tool.id(), element)
    }

    /// A tool's own button clicked.
    fn run_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        match tool {
            Tool::Submit => self.open_submit(cx),
            Tool::Approve => window.dispatch_action(Box::new(super::ApproveRequest), cx),
            Tool::Merge => self.open_merge(cx),
            Tool::Revert => self.revert_request(cx),
            Tool::CherryPick => self.search(super::palette_lists::CHERRY_PICK, cx),
            Tool::AskAgent => window.dispatch_action(Box::new(super::SendToAgent), cx),
            Tool::CopyLink => self.copy_page_link(cx),
            Tool::OpenHost => {
                let url = (self.current_request(cx)).and_then(|iid| self.request_url(iid, cx));
                if let Some(url) = url {
                    cx.open_url(&url);
                }
            }
            Tool::Refresh => window.dispatch_action(Box::new(super::Refresh), cx),
            Tool::MarkViewed => window.dispatch_action(Box::new(super::ToggleAllReviewed), cx),
            Tool::Separator | Tool::Space => {}
        }
    }

    /// A tool in the bar being edited: dragged to another place or out of the bar, a tool or the default set dropped
    /// before it; its own click does nothing meanwhile.
    fn draggable(
        &self,
        action: BarAction,
        tool: Tool,
        n: usize,
        cx: &mut Context<Self>,
    ) -> BarAction {
        let element = div()
            .id(SharedString::from(format!("bar-edit-{n}")))
            .relative()
            .flex_none()
            .flex()
            .child(action.element)
            .child(
                div()
                    .id(SharedString::from(format!("bar-edit-grip-{n}")))
                    .absolute()
                    .inset_0()
                    .occlude()
                    .cursor_grab()
                    .rounded(px(6.))
                    .hover(|s| s.bg(theme::hover()))
                    .on_drag(
                        DragTool {
                            tool,
                            from: Some(n),
                        },
                        |d, _, _, cx| cx.new(|_| d.clone()),
                    )
                    .drag_over::<DragTool>(|s, _, _, _| {
                        s.border_l_2().border_color(theme::accent())
                    })
                    .drag_over::<DragDefault>(|s, _, _, _| s.bg(theme::selected()))
                    .on_drop(cx.listener(move |this, d: &DragTool, _, cx| {
                        this.drop_tool(d.tool, d.from, Some(n), cx)
                    }))
                    .on_drop(cx.listener(|this, d: &DragDefault, _, cx| this.reset_bar(d.0, cx))),
            )
            .into_any_element();
        BarAction::new(action.id, element)
    }

    /// The bar's end while it is edited: a tool dropped there goes last.
    fn bar_end(&self, count: usize, cx: &mut Context<Self>) -> BarAction {
        BarAction::new(
            "bar-edit-end",
            div()
                .id("bar-edit-end")
                .flex_none()
                .w(px(28.))
                .h(px(24.))
                .rounded(px(6.))
                .border_1()
                .border_dashed()
                .border_color(theme::faint())
                .drag_over::<DragTool>(|s, _, _, _| s.border_color(theme::accent()))
                .drag_over::<DragDefault>(|s, _, _, _| s.border_color(theme::accent()))
                .on_drop(cx.listener(move |this, d: &DragTool, _, cx| {
                    this.drop_tool(d.tool, d.from, Some(count), cx)
                }))
                .on_drop(cx.listener(|this, d: &DragDefault, _, cx| this.reset_bar(d.0, cx))),
        )
    }

    /// The sheet's state's bar, as it is set now: only while a merge request is the page, the sheet left open on
    /// another page shows nothing there.
    fn edited(&self) -> Option<(BarState, Vec<Tool>)> {
        let (on, state) = self.customizing?;
        let shown = match self.shown_page() {
            Some(super::nav::Page::Request(iid)) => iid == on,
            _ => false,
        };
        if !shown || self.zen.is_some() {
            return None;
        }
        Some((state, self.bars.of(state)))
    }

    /// `tool`, from the palette or from place `from`, put at place `at` (the end when none); out of the bar when
    /// `at` is none and it came from it.
    fn drop_tool(
        &mut self,
        tool: Tool,
        from: Option<usize>,
        at: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let Some((state, mut tools)) = self.edited() else {
            return;
        };
        let mut at = at;
        if let Some(from) = from.filter(|&f| f < tools.len()) {
            tools.remove(from);
            at = at.map(|a| if a > from { a - 1 } else { a });
        } else if !tool.repeats() && tools.contains(&tool) {
            // Once in the bar: from the palette, it moves to where it was dropped.
            let was = tools.iter().position(|t| *t == tool).unwrap_or(0);
            tools.remove(was);
            at = at.map(|a| if a > was { a - 1 } else { a });
        }
        if let Some(at) = at {
            tools.insert(at.min(tools.len()), tool);
        } else if from.is_none() {
            tools.push(tool);
        }
        self.bars.put(state, tools);
        self.bars.save();
        cx.notify();
    }

    /// State `state`'s bar back to its default set.
    fn reset_bar(&mut self, state: BarState, cx: &mut Context<Self>) {
        if let Some((_, picked)) = self.customizing.as_mut() {
            *picked = state;
        }
        self.bars.put(state, default_bar(state));
        self.bars.save();
        cx.notify();
    }

    /// Customize bar…: the sheet, on the request's own state.
    pub(super) fn open_bar_sheet(&mut self, cx: &mut Context<Self>) {
        self.customizing = (self.current_request(cx)).zip(self.request_bar_state(cx));
        cx.notify();
    }

    fn set_show(&mut self, show: Show, cx: &mut Context<Self>) {
        self.bars.show = show;
        self.bars.save();
        cx.notify();
    }

    /// The sheet under the page's header (D1): the state whose bar it is (D3), its palette, its default set, then
    /// what it applies to, Show and Done. A tool of the bar dropped on it leaves the bar.
    pub(super) fn render_bar_sheet(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (state, tools) = self.edited()?;
        let own = self.request_bar_state(cx);
        let states = BarState::ALL
            .into_iter()
            .fold(artoo_ui_kit::controls::group(), |group, s| {
                group.child(
                    artoo_ui_kit::controls::chip(
                        SharedString::from(format!("bar-state-{}", s.key())),
                        s.label(),
                        s == state,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some((_, picked)) = this.customizing.as_mut() {
                                *picked = s;
                            }
                            cx.notify();
                        },
                    )),
                )
            });
        let tiles = palette(state).into_iter().map(|tool| {
            let held = !tool.repeats() && tools.contains(&tool);
            let label = self.tool_label(tool);
            div()
                .id(SharedString::from(format!("bar-tile-{}", tool.id())))
                .w(px(102.))
                .py(px(6.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .rounded(px(6.))
                .cursor_grab()
                .hover(|s| s.bg(theme::hover()))
                // Already in the bar: lit, as Design's Approve.
                .child(
                    tile_glyph(tool, false)
                        .when(held, |g| g.bg(theme::accent()).text_color(theme::base())),
                )
                .child(
                    div()
                        .max_w_full()
                        .px(px(2.))
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(super::hover::cut(
                            SharedString::from(format!("bar-tile-name-{}", tool.id())),
                            label,
                        )),
                )
                .on_drag(DragTool { tool, from: None }, |d, _, _, cx| {
                    cx.new(|_| d.clone())
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.drop_tool(tool, None, None, cx)
                }))
        });
        let default_set = default_bar(state).into_iter().map(|tool| {
            div()
                .flex_none()
                .px(px(8.))
                .h(px(24.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme::island_border())
                .text_size(px(12.))
                .text_color(theme::text())
                .child(
                    icons::icon(tool.icon())
                        .size(px(13.))
                        .text_color(theme::muted()),
                )
                .child(self.tool_label(tool))
        });
        let said = match own {
            Some(own) if own != state => format!(
                "Each state keeps its own bar; this request is {}, so its bar is {}'s",
                own.label().to_lowercase(),
                own.label()
            ),
            _ => "For every merge request".to_owned(),
        };
        let shows = Show::ALL
            .into_iter()
            .fold(artoo_ui_kit::controls::group(), |group, show| {
                group.child(
                    artoo_ui_kit::controls::chip(
                        SharedString::from(format!("bar-show-{}", show.key())),
                        show.label(),
                        self.bars.show == show,
                    )
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.set_show(show, cx)),
                    ),
                )
            });
        let sheet = artoo_ui_kit::components::floating_card()
            .id("bar-sheet")
            .occlude()
            .w(px(644.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(13.))
            // A tool of the bar dropped here leaves it.
            .drag_over::<DragTool>(|s, d, _, _| match d.from {
                Some(_) => s.border_color(theme::removed()),
                None => s,
            })
            .on_drop(cx.listener(|this, d: &DragTool, _, cx| {
                if d.from.is_some() {
                    this.drop_tool(d.tool, d.from, None, cx)
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(theme::text())
                            .child("Drag what you use into the bar, or out of it"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .child("The bar when it is"),
                    )
                    .child(states),
            )
            .child(div().flex().flex_wrap().children(tiles))
            .child(div().h(px(1.)).bg(theme::island_border()))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .child("…or drag the default set back"),
            )
            .child(
                div()
                    .id("bar-default-set")
                    .p(px(6.))
                    .flex()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::island_border())
                    .cursor_grab()
                    .children(default_set)
                    .on_drag(DragDefault(state), |d, _, _, cx| cx.new(|_| d.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .child(said),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .child("Show"),
                    )
                    .child(shows)
                    .child(
                        artoo_ui_kit::controls::bar_button("bar-sheet-done", "Done", "", true)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.customizing = None;
                                cx.notify();
                            })),
                    ),
            );
        Some(
            gpui::deferred(div().absolute().top(px(46.)).right(px(4.)).child(sheet))
                .with_priority(2)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_kept_and_read_back() {
        let mut bars = Bars::default();
        bars.put(
            BarState::Open,
            vec![
                Tool::Merge,
                Tool::Separator,
                Tool::CopyLink,
                Tool::Separator,
            ],
        );
        bars.show = Show::Icon;
        let text = bars.to_string();
        assert_eq!(
            text,
            "request.open=merge,separator,copy-link,separator\nshow=icon\n"
        );
        assert_eq!(Bars::parse(&text), bars);
    }

    #[test]
    fn a_state_holds_only_what_can_happen_in_it() {
        // Merge on a merged request, a tool twice and a word nobody knows: dropped.
        let bars = Bars::parse("request.merged=merge,host,host,nope,copy-link\n");
        assert_eq!(
            bars.of(BarState::Merged),
            vec![Tool::OpenHost, Tool::CopyLink]
        );
        // Not set, its default.
        assert_eq!(bars.of(BarState::Open), default_bar(BarState::Open));
        for state in BarState::ALL {
            let can = palette(state);
            assert!(
                default_bar(state).iter().all(|t| can.contains(t)),
                "{state:?}"
            );
        }
    }

    #[test]
    fn its_default_is_not_kept() {
        let mut bars = Bars::default();
        bars.put(BarState::Closed, default_bar(BarState::Closed));
        assert_eq!(bars.to_string(), "");
    }
}
