//! Lucide icons (ISC licence, https://lucide.dev), embedded: the app is offline and uses one icon
//! set, 1.75 px strokes with round caps, drawn in the text colour. The kit holds the icons the app and every plugin
//! share; a plugin's own are its own (`add`), drawn the same way by name.

use super::px;
use gpui::{AssetSource, Result, SharedString, Svg, prelude::*, svg};
use std::borrow::Cow;
use std::sync::{OnceLock, RwLock};

/// An icon's SVG in the kit's style from lucide's shapes: `lucide!(r#"<path d="…"/>"#)`. A plugin draws its own icons
/// with it (`add`), so they stand beside the kit's.
#[macro_export]
macro_rules! lucide {
    ($($body:literal)+) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" "#,
            r#"stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#,
            $($body,)+
            "</svg>"
        )
    };
}

const ICONS: &[(&str, &str)] = &[
    // A label (Tasks' Labels list, as the design draws it: the owner, 2026-11-26).
    (
        "tag",
        lucide!(
            r#"<path d="M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z"/>"#
            r#"<circle cx="7.5" cy="7.5" r=".5" fill="black"/>"#
        ),
    ),
    // The composer's ☺ (#240).
    (
        "smile-plus",
        lucide!(
            r#"<path d="M22 11v1a10 10 0 1 1-9-10"/>"#
            r#"<path d="M8 14s1.5 2 4 2 4-2 4-2"/>"#
            r#"<line x1="9" x2="9.01" y1="9" y2="9"/>"#
            r#"<line x1="15" x2="15.01" y1="9" y2="9"/>"#
            r#"<path d="M16 5h6"/><path d="M19 2v6"/>"#
        ),
    ),
    // The working tree's two parts (Design round 14, W2): a ring with a dot, in the next commit; a dashed ring, only on disk.
    (
        "staged",
        lucide!(
            r#"<circle cx="12" cy="12" r="8.5"/>"#
            r#"<circle cx="12" cy="12" r="3.5" fill="black" stroke="none"/>"#
        ),
    ),
    (
        "not-staged",
        lucide!(r#"<circle cx="12" cy="12" r="8.5" stroke-dasharray="3.4 3"/>"#),
    ),
    (
        "columns",
        lucide!(
            r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#
            r#"<path d="M12 3v18"/>"#
        ),
    ),
    (
        "rows",
        lucide!(
            r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#
            r#"<path d="M3 12h18"/>"#
        ),
    ),
    (
        "chevrons-up-down",
        lucide!(r#"<path d="m7 15 5 5 5-5"/>"# r#"<path d="m7 9 5-5 5 5"/>"#),
    ),
    (
        "chevrons-down-up",
        lucide!(r#"<path d="m7 20 5-5 5 5"/>"# r#"<path d="m7 4 5 5 5-5"/>"#),
    ),
    // `⋯`: what a bar had no room for (#186).
    (
        "ellipsis",
        lucide!(
            r#"<circle cx="12" cy="12" r="1"/>"#
            r#"<circle cx="19" cy="12" r="1"/>"#
            r#"<circle cx="5" cy="12" r="1"/>"#
        ),
    ),
    // Sign out (Design round 74 A2).
    (
        "log-out",
        lucide!(
            r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/>"#
            r#"<path d="m16 17 5-5-5-5"/>"#
            r#"<path d="M21 12H9"/>"#
        ),
    ),
    (
        "update",
        lucide!(
            r#"<circle cx="12" cy="12" r="10"/>"#
            r#"<path d="m16 12-4-4-4 4"/>"#
            r#"<path d="M12 16V8"/>"#
        ),
    ),
    (
        "flag",
        lucide!(
            r#"<path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z"/>"#
            r#"<line x1="4" x2="4" y1="22" y2="15"/>"#
        ),
    ),
    (
        "refresh",
        lucide!(
            r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/>"#
            r#"<path d="M21 3v5h-5"/>"#
            r#"<path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/>"#
            r#"<path d="M8 16H3v5"/>"#
        ),
    ),
    (
        "open",
        lucide!(
            r#"<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>"#
        ),
    ),
    (
        "settings",
        lucide!(
            r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/>"#
            r#"<circle cx="12" cy="12" r="3"/>"#
        ),
    ),
    (
        "search",
        lucide!(r#"<circle cx="11" cy="11" r="8"/>"# r#"<path d="m21 21-4.3-4.3"/>"#),
    ),
    (
        "eye",
        lucide!(
            r#"<path d="M2.06 12.35a1 1 0 0 1 0-.7 10.75 10.75 0 0 1 19.88 0 1 1 0 0 1 0 .7 10.75 10.75 0 0 1-19.88 0"/>"#
            r#"<circle cx="12" cy="12" r="3"/>"#
        ),
    ),
    // Hiding what stays kept.
    (
        "eye-off",
        lucide!(
            r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/>"#
            r#"<path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/>"#
            r#"<path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/>"#
            r#"<path d="m2 2 20 20"/>"#
        ),
    ),
    ("check", lucide!(r#"<path d="M20 6 9 17l-5-5"/>"#)),
    // A description's task, done and not (The Design's `.task`: check-square and square).
    (
        "check-square",
        lucide!(r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"# r#"<path d="m9 12 2 2 4-4"/>"#),
    ),
    (
        "square",
        lucide!(r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#),
    ),
    (
        "book-open",
        lucide!(
            r#"<path d="M12 7v14"/>"#
            r#"<path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/>"#
        ),
    ),
    (
        "folder-search",
        lucide!(
            r#"<path d="M10.7 20H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H20a2 2 0 0 1 2 2v4.1"/>"#
            r#"<path d="m21 21-1.9-1.9"/>"#
            r#"<circle cx="17" cy="17" r="3"/>"#
        ),
    ),
    (
        "history",
        lucide!(
            r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/>"#
            r#"<path d="M3 3v5h5"/>"#
            r#"<path d="M12 7v5l4 2"/>"#
        ),
    ),
    // A theme that is light, and a theme's colours under the contrast floor (the code theme's list).
    (
        "sun",
        lucide!(
            r#"<circle cx="12" cy="12" r="4"/>"#
            r#"<path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/>"#
            r#"<path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/>"#
            r#"<path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#
        ),
    ),
    (
        "palette",
        lucide!(
            r#"<circle cx="13.5" cy="6.5" r="1"/><circle cx="17.5" cy="10.5" r="1"/>"#
            r#"<circle cx="8.5" cy="7.5" r="1"/><circle cx="6.5" cy="12.5" r="1"/>"#
            r#"<path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.65-.75 1.65-1.69 0-.44-.18-.84-.44-1.13-.29-.29-.44-.65-.44-1.13a1.64 1.64 0 0 1 1.67-1.67h2c3.05 0 5.55-2.5 5.55-5.55C21.97 6.01 17.46 2 12 2z"/>"#
        ),
    ),
    // A plugin's row: restart to finish, no build for this Artoo.
    (
        "refresh-cw",
        lucide!(
            r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>"#
            r#"<path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>"#
        ),
    ),
    // Where plugins are searched (Design round 74 B1).
    (
        "list-filter",
        lucide!(r#"<path d="M3 6h18"/><path d="M7 12h10"/><path d="M10 18h4"/>"#),
    ),
    // A license (Design round 74 B2).
    (
        "scale",
        lucide!(
            r#"<path d="m16 16 3-8 3 8c-.87.65-1.92 1-3 1s-2.13-.35-3-1Z"/>"#
            r#"<path d="m2 16 3-8 3 8c-.87.65-1.92 1-3 1s-2.13-.35-3-1Z"/>"#
            r#"<path d="M7 21h10"/><path d="M12 3v18"/><path d="M3 7h2c2 0 5-1 7-2 2 1 5 2 7 2h2"/>"#
        ),
    ),
    // An order (Design round 74 B1).
    (
        "arrow-down-wide-narrow",
        lucide!(
            r#"<path d="m3 16 4 4 4-4"/><path d="M7 20V4"/><path d="M11 4h10"/><path d="M11 8h7"/>"#
            r#"<path d="M11 12h4"/>"#
        ),
    ),
    (
        "package-x",
        lucide!(
            r#"<path d="M21 10V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l2-1.14"/>"#
            r#"<path d="m7.5 4.27 9 5.15"/><path d="M3.29 7 12 12l8.71-5"/><path d="M12 22V12"/><path d="m17 13 5 5m-5 0 5-5"/>"#
        ),
    ),
    // An agent connected, and one not yet (a dashed ring).
    (
        "circle-check",
        lucide!(r#"<circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/>"#),
    ),
    (
        "circle-dot",
        lucide!(r#"<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="1"/>"#),
    ),
    // A profile with part of Artoo in it, an agent with limits: a ring, its right half full.
    (
        "circle-half",
        lucide!(
            r#"<circle cx="12" cy="12" r="8.5" opacity=".5"/>"#
            r#"<path d="M12 3.5a8.5 8.5 0 0 1 0 17"/>"#
        ),
    ),
    // An issue begun: a ring round a half-full disc.
    (
        "circle-started",
        lucide!(
            r#"<circle cx="12" cy="12" r="9"/>"#
            r#"<path d="M12 6.5a5.5 5.5 0 0 1 0 11z" fill="black" stroke="none"/>"#
        ),
    ),
    (
        "circle-dashed",
        lucide!(r#"<circle cx="12" cy="12" r="8.5" stroke-dasharray="3.4 3"/>"#),
    ),
    // A plugin's group in Settings → Notifications.
    (
        "plug",
        lucide!(
            r#"<path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/>"#
            r#"<path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/>"#
        ),
    ),
    (
        "contrast",
        lucide!(r#"<circle cx="12" cy="12" r="9"/><path d="M12 17a5 5 0 0 0 0-10v10z"/>"#),
    ),
    // Archive, a comment already read (#199).
    (
        "archive",
        lucide!(
            r#"<rect width="20" height="5" x="2" y="3" rx="1"/>"#
            r#"<path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/>"#
            r#"<path d="M10 12h4"/>"#
        ),
    ),
    // ⌘K's Next merge request (#192).
    (
        "down",
        lucide!(r#"<path d="M12 5v14"/>"# r#"<path d="m19 12-7 7-7-7"/>"#),
    ),
    (
        "up",
        lucide!(r#"<path d="m5 12 7-7 7 7"/>"# r#"<path d="M12 19V5"/>"#),
    ),
    (
        "x",
        lucide!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#),
    ),
    // Settings' Keyboard (Design round 66).
    (
        "keyboard",
        lucide!(
            r#"<path d="M10 8h.01"/><path d="M12 12h.01"/><path d="M14 8h.01"/><path d="M16 12h.01"/><path d="M18 8h.01"/><path d="M6 8h.01"/><path d="M7 16h10"/><path d="M8 12h.01"/><rect width="20" height="16" x="2" y="4" rx="2"/>"#
        ),
    ),
    // Settings → Notifications' Sound (Design round 90, A2).
    (
        "volume",
        lucide!(
            r#"<path d="M11 4.7a.7.7 0 0 0-1.2-.5L6.4 7.6A1.4 1.4 0 0 1 5.4 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.4a1.4 1.4 0 0 1 1 .4l3.4 3.4a.7.7 0 0 0 1.2-.5z"/><path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.4 18.4a9 9 0 0 0 0-12.8"/>"#
        ),
    ),
    (
        "bell",
        lucide!(
            r#"<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>"#
        ),
    ),
    (
        "alert",
        lucide!(
            r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/>"#
            r#"<path d="M12 9v4"/><path d="M12 17h.01"/>"#
        ),
    ),
    // The composer's markdown helpers, and T that holds them when its box is narrow (#129).
    (
        "type",
        lucide!(
            r#"<polyline points="4 7 4 4 20 4 20 7"/>"#
            r#"<line x1="9" x2="15" y1="20" y2="20"/>"#
            r#"<line x1="12" x2="12" y1="4" y2="20"/>"#
        ),
    ),
    (
        "bold",
        lucide!(
            r#"<path d="M6 12h9a4 4 0 0 1 0 8H7a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h7a4 4 0 0 1 0 8"/>"#
        ),
    ),
    (
        "italic",
        lucide!(
            r#"<line x1="19" x2="10" y1="4" y2="4"/>"#
            r#"<line x1="14" x2="5" y1="20" y2="20"/>"#
            r#"<line x1="15" x2="9" y1="4" y2="20"/>"#
        ),
    ),
    (
        "strikethrough",
        lucide!(
            r#"<path d="M16 4H9a3 3 0 0 0-2.83 4"/>"#
            r#"<path d="M14 12a4 4 0 0 1 0 8H6"/>"#
            r#"<line x1="4" x2="20" y1="12" y2="12"/>"#
        ),
    ),
    (
        "code",
        lucide!(r#"<polyline points="16 18 22 12 16 6"/>"# r#"<polyline points="8 6 2 12 8 18"/>"#),
    ),
    (
        "link",
        lucide!(
            r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/>"#
            r#"<path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#
        ),
    ),
    (
        "heading",
        lucide!(r#"<path d="M6 12h12"/>"# r#"<path d="M6 20V4"/>"# r#"<path d="M18 20V4"/>"#),
    ),
    (
        "quote",
        lucide!(
            r#"<path d="M17 6H3"/>"#
            r#"<path d="M21 12H8"/>"#
            r#"<path d="M21 18H8"/>"#
            r#"<path d="M3 12v6"/>"#
        ),
    ),
    // View, a glyph named in its tooltip (round 76 B).
    (
        "sliders",
        lucide!(
            r#"<line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/>"#
            r#"<line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/>"#
            r#"<line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/>"#
            r#"<line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/>"#
            r#"<line x1="16" x2="16" y1="18" y2="22"/>"#
        ),
    ),
    // A view switch's Tree (round 76 B): a list folded in under its parent.
    (
        "tree",
        lucide!(
            r#"<path d="M21 12h-8"/>"#
            r#"<path d="M21 6H8"/>"#
            r#"<path d="M21 18h-8"/>"#
            r#"<path d="M3 6v4c0 1.1.9 2 2 2h3"/>"#
            r#"<path d="M3 10v6c0 1.1.9 2 2 2h3"/>"#
        ),
    ),
    (
        "list",
        lucide!(
            r#"<path d="M3 12h.01"/>"#
            r#"<path d="M3 18h.01"/>"#
            r#"<path d="M3 6h.01"/>"#
            r#"<path d="M8 12h13"/>"#
            r#"<path d="M8 18h13"/>"#
            r#"<path d="M8 6h13"/>"#
        ),
    ),
    (
        "list-ordered",
        lucide!(
            r#"<path d="M10 12h11"/>"#
            r#"<path d="M10 18h11"/>"#
            r#"<path d="M10 6h11"/>"#
            r#"<path d="M4 10h2"/>"#
            r#"<path d="M4 6h1v4"/>"#
            r#"<path d="M6 18H4c0-1 2-2 2-3s-1-1.5-2-1"/>"#
        ),
    ),
    (
        "list-checks",
        lucide!(
            r#"<path d="m3 17 2 2 4-4"/>"#
            r#"<path d="m3 7 2 2 4-4"/>"#
            r#"<path d="M13 6h8"/>"#
            r#"<path d="M13 12h8"/>"#
            r#"<path d="M13 18h8"/>"#
        ),
    ),
    (
        "code-block",
        lucide!(
            r#"<path d="m10 9-3 3 3 3"/>"#
            r#"<path d="m14 15 3-3-3-3"/>"#
            r#"<rect x="3" y="3" width="18" height="18" rx="2"/>"#
        ),
    ),
    ("back", lucide!(r#"<path d="m15 18-6-6 6-6"/>"#)),
    ("minus", lucide!(r#"<path d="M5 12h14"/>"#)),
    (
        "plus",
        lucide!(r#"<path d="M5 12h14"/>"# r#"<path d="M12 5v14"/>"#),
    ),
    (
        "bug",
        lucide!(
            r#"<path d="m8 2 1.88 1.88"/>"#
            r#"<path d="M14.12 3.88 16 2"/>"#
            r#"<path d="M9 7.13v-1a3.003 3.003 0 1 1 6 0v1"/>"#
            r#"<path d="M12 20c-3.3 0-6-2.7-6-6v-3a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v3c0 3.3-2.7 6-6 6"/>"#
            r#"<path d="M12 20v-9"/>"#
            r#"<path d="M6.53 9C4.6 8.8 3 7.1 3 5"/>"#
            r#"<path d="M6 13H2"/>"#
            r#"<path d="M3 21c0-2.1 1.7-3.9 3.8-4"/>"#
            r#"<path d="M20.97 5c0 2.1-1.6 3.8-3.5 4"/>"#
            r#"<path d="M22 13h-4"/>"#
            r#"<path d="M17.2 17c2.1.1 3.8 1.9 3.8 4"/>"#
        ),
    ),
    (
        "check-check",
        lucide!(
            r#"<path d="M18 6 7 17l-5-5"/>"#
            r#"<path d="m22 10-7.5 7.5L13 16"/>"#
        ),
    ),
    (
        "external",
        lucide!(
            r#"<path d="M15 3h6v6"/>"#
            r#"<path d="M10 14 21 3"/>"#
            r#"<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#
        ),
    ),
    (
        "download",
        lucide!(
            r#"<path d="M12 15V3"/>"#
            r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>"#
            r#"<path d="m7 10 5 5 5-5"/>"#
        ),
    ),
    // The plugins' row at the menu's foot, and their page (#176).
    (
        "puzzle",
        lucide!(
            r#"<path d="M15.39 4.39a1 1 0 0 0 1.68-.474 2.5 2.5 0 1 1 3.014 3.015 1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474 2.5 2.5 0 1 0-3.014 3.015 1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474 2.5 2.5 0 1 1-3.014-3.015 1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474 2.5 2.5 0 1 0 3.014-3.015 1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z"/>"#
        ),
    ),
    // A comment's clip: a file or an image attached (#214).
    (
        "paperclip",
        lucide!(
            r#"<path d="m16 6-8.414 8.586a2 2 0 0 0 2.829 2.829l8.414-8.586a4 4 0 1 0-5.657-5.657l-8.379 8.551a6 6 0 1 0 8.485 8.485l8.379-8.551"/>"#
        ),
    ),
    // A plugin's stars on GitHub (#176).
    (
        "star",
        lucide!(
            r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/>"#
        ),
    ),
    (
        "image",
        lucide!(
            r#"<rect width="18" height="18" x="3" y="3" rx="2" ry="2"/>"#
            r#"<circle cx="9" cy="9" r="2"/>"#
            r#"<path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>"#
        ),
    ),
    ("forward", lucide!(r#"<path d="m9 18 6-6-6-6"/>"#)),
    ("chevron", lucide!(r#"<path d="m6 9 6 6 6-6"/>"#)),
    // The Design's `undo` (its ui.js): Revert.
    (
        "undo",
        lucide!(r#"<path d="M9 14 4 9l5-5"/>"# r#"<path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"#),
    ),
    // The Design's `finder` and `drive` (its ui.js): where a folder opens, and the disk.
    (
        "finder",
        lucide!(
            r#"<rect width="18" height="18" x="3" y="3" rx="3"/>"#
            r#"<path d="M12 3c-1.5 3-2 6-1.5 9.5H12"/>"#
            r#"<path d="M8 8v1.5"/>"#
            r#"<path d="M16 8v1.5"/>"#
            r#"<path d="M7.5 15.5c2.5 2 6.5 2 9 0"/>"#
        ),
    ),
    (
        "drive",
        lucide!(
            r#"<line x1="22" x2="2" y1="12" y2="12"/>"#
            r#"<path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#
            r#"<line x1="6" x2="6.01" y1="16" y2="16"/>"#
            r#"<line x1="10" x2="10.01" y1="16" y2="16"/>"#
        ),
    ),
    (
        "house",
        lucide!(
            r#"<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/>"#
            r#"<path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#
        ),
    ),
    (
        "text-align-start",
        lucide!(r#"<path d="M21 6H3"/><path d="M15 12H3"/><path d="M17 18H3"/>"#),
    ),
    ("chevron-right", lucide!(r#"<path d="m9 18 6-6-6-6"/>"#)),
    ("chevron-left", lucide!(r#"<path d="m15 18-6-6 6-6"/>"#)),
    ("chevron-down", lucide!(r#"<path d="m6 9 6 6 6-6"/>"#)),
    ("chevron-up", lucide!(r#"<path d="m18 15-6-6-6 6"/>"#)),
    (
        "sidebar",
        lucide!(r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"# r#"<path d="M9 3v18"/>"#),
    ),
    (
        "files",
        lucide!(
            r#"<path d="M20 7h-3a2 2 0 0 1-2-2V2"/>"#
            r#"<path d="M9 18a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h7l4 4v10a2 2 0 0 1-2 2Z"/>"#
            r#"<path d="M3 7.6v12.8A1.6 1.6 0 0 0 4.6 22h9.8"/>"#
        ),
    ),
    (
        "pull-request",
        lucide!(
            r#"<circle cx="18" cy="18" r="3"/>"#
            r#"<circle cx="6" cy="6" r="3"/>"#
            r#"<path d="M13 6h3a2 2 0 0 1 2 2v7"/>"#
            r#"<line x1="6" x2="6" y1="9" y2="21"/>"#
        ),
    ),
    (
        "arrow-up",
        lucide!(r#"<path d="m5 12 7-7 7 7"/>"# r#"<path d="M12 19V5"/>"#),
    ),
    (
        "arrow-down",
        lucide!(r#"<path d="M12 5v14"/>"# r#"<path d="m19 12-7 7-7-7"/>"#),
    ),
    (
        "merge",
        lucide!(
            r#"<circle cx="18" cy="18" r="3"/>"#
            r#"<circle cx="6" cy="6" r="3"/>"#
            r#"<path d="M6 21V9a9 9 0 0 0 9 9"/>"#
        ),
    ),
    (
        "clock",
        lucide!(r#"<circle cx="12" cy="12" r="10"/>"# r#"<path d="M12 6v6l4 2"/>"#),
    ),
    (
        "user-check",
        lucide!(
            r#"<path d="m16 11 2 2 4-4"/>"#
            r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/>"#
            r#"<circle cx="9" cy="7" r="4"/>"#
        ),
    ),
    (
        "bookmark",
        lucide!(r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#),
    ),
    (
        "pin",
        lucide!(
            r#"<path d="M12 17v5"/>"#
            r#"<path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#
        ),
    ),
    // The menus of the window's pages (Design round 77): New subgroup…, Move to ▸, Ungroup.
    (
        "folder-plus",
        lucide!(
            r#"<path d="M12 10v6"/><path d="M9 13h6"/>"#
            r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
        ),
    ),
    (
        "folders",
        lucide!(
            r#"<path d="M20 17a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3.9a2 2 0 0 1-1.69-.9l-.81-1.2a2 2 0 0 0-1.67-.9H8a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2Z"/>"#
            r#"<path d="M2 8v11a2 2 0 0 0 2 2h14"/>"#
        ),
    ),
    (
        "ungroup",
        lucide!(
            r#"<rect width="8" height="6" x="5" y="4" rx="1"/>"#
            r#"<rect width="8" height="6" x="11" y="14" rx="1"/>"#
        ),
    ),
    // A pinned page's Unpin (Design round 77, A3).
    (
        "pin-off",
        lucide!(
            r#"<path d="M12 17v5"/>"#
            r#"<path d="M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89"/>"#
            r#"<path d="m2 2 20 20"/>"#
            r#"<path d="M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11"/>"#
        ),
    ),
    (
        "corner-left-up",
        lucide!(r#"<path d="M14 9 9 4 4 9"/>"# r#"<path d="M20 20h-7a4 4 0 0 1-4-4V4"/>"#),
    ),
    (
        "message",
        lucide!(r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#),
    ),
    // A pipeline's and an approval's state: passed, failed, running, pending, canceled (requests' rows).
    (
        "circle-x",
        lucide!(r#"<circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/>"#),
    ),
    // `unfold`'s way back: what it opened folds again.
    (
        "fold",
        lucide!(
            r#"<path d="M12 22v-6"/><path d="M12 8V2"/><path d="M4 12H2"/><path d="M10 12H8"/><path d="M16 12h-2"/><path d="M22 12h-2"/><path d="m15 19-3-3-3 3"/><path d="m15 5-3 3-3-3"/>"#
        ),
    ),
    // A run of unchanged lines folded away: a click opens it.
    (
        "unfold",
        lucide!(
            r#"<path d="M12 22v-6"/><path d="M12 8V2"/><path d="M4 12H2"/><path d="M10 12H8"/><path d="M16 12h-2"/><path d="M22 12h-2"/><path d="m15 19-3 3-3-3"/><path d="m15 5-3-3-3 3"/>"#
        ),
    ),
    (
        "loader",
        lucide!(r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"/>"#),
    ),
    // Material 3 Expressive's loading indicator, a soft seven-lobed shape turned 12° (Design round 69 A5): a
    // pipeline running, work with no known end.
    (
        "morph",
        lucide!(
            r#"<path fill="black" stroke="none" d="M21.39 14.00L21.08 14.56L20.46 15.00L19.64 15.28L18.76 15.44L17.97 15.55L17.37 15.69L17.03 15.96L16.92 16.43L16.96 17.09L17.06 17.92L17.09 18.82L16.97 19.66L16.65 20.30L16.13 20.65L15.46 20.67L14.72 20.37L13.99 19.86L13.35 19.26L12.80 18.75L12.34 18.45L11.92 18.43L11.47 18.71L10.95 19.22L10.34 19.83L9.64 20.38L8.91 20.74L8.22 20.79L7.67 20.51L7.29 19.91L7.12 19.10L7.11 18.20L7.18 17.35L7.22 16.65L7.12 16.17L6.80 15.88L6.24 15.74L5.47 15.66L4.59 15.53L3.74 15.29L3.07 14.90L2.70 14.36L2.68 13.73L3.01 13.06L3.60 12.44L4.31 11.90L5.00 11.45L5.50 11.06L5.74 10.67L5.68 10.22L5.38 9.65L4.94 8.97L4.50 8.18L4.22 7.37L4.19 6.63L4.46 6.06L5.03 5.72L5.80 5.63L6.67 5.76L7.52 6.00L8.26 6.24L8.83 6.34L9.24 6.21L9.53 5.81L9.78 5.15L10.06 4.35L10.43 3.53L10.92 2.86L11.50 2.47L12.13 2.43L12.73 2.76L13.25 3.38L13.66 4.17L13.98 4.98L14.25 5.66L14.54 6.09L14.93 6.25L15.48 6.16L16.18 5.91L17.02 5.64L17.89 5.46L18.68 5.49L19.29 5.77L19.62 6.31L19.66 7.03L19.43 7.84L19.03 8.65L18.60 9.36L18.29 9.96L18.21 10.42L18.41 10.81L18.90 11.18L19.58 11.60L20.31 12.11L20.95 12.70L21.34 13.35L21.39 14.00Z"/>"#
        ),
    ),
    ("circle", lucide!(r#"<circle cx="12" cy="12" r="10"/>"#)),
    (
        "circle-slash",
        lucide!(r#"<circle cx="12" cy="12" r="10"/><line x1="9" x2="15" y1="15" y2="9"/>"#),
    ),
    // A pipeline run, a manual job played (#257).
    (
        "play",
        lucide!(
            r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#
        ),
    ),
    // The Pipelines window's icon in the stripe (#257).
    (
        "workflow",
        lucide!(
            r#"<rect width="8" height="8" x="3" y="3" rx="2"/><path d="M7 11v4a2 2 0 0 0 2 2h4"/>"#
            r#"<rect width="8" height="8" x="13" y="13" rx="2"/>"#
        ),
    ),
    (
        "info",
        lucide!(r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#),
    ),
    (
        "key",
        lucide!(
            r#"<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/>"#
            r#"<circle cx="16.5" cy="7.5" r=".5" fill="black"/>"#
        ),
    ),
    (
        "terminal",
        lucide!(
            r#"<polyline points="4 17 10 11 4 5"/>"#
            r#"<line x1="12" x2="20" y1="19" y2="19"/>"#
        ),
    ),
    (
        "app",
        lucide!(
            r#"<rect x="2" y="4" width="20" height="16" rx="2"/>"#
            r#"<path d="M10 4v4"/>"#
            r#"<path d="M2 8h20"/>"#
            r#"<path d="M6 4v4"/>"#
        ),
    ),
    (
        "inbox",
        lucide!(
            r#"<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/>"#
            r#"<path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#
        ),
    ),
    (
        "commit",
        lucide!(
            r#"<circle cx="12" cy="12" r="3"/>"#
            r#"<line x1="3" x2="9" y1="12" y2="12"/><line x1="15" x2="21" y1="12" y2="12"/>"#
        ),
    ),
    (
        "users",
        lucide!(
            r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/>"#
            r#"<circle cx="9" cy="7" r="4"/>"#
            r#"<path d="M22 21v-2a4 4 0 0 0-3-3.87"/>"#
            r#"<path d="M16 3.13a4 4 0 0 1 0 7.75"/>"#
        ),
    ),
    (
        "reply",
        lucide!(r#"<path d="M9 17 4 12l5-5"/>"# r#"<path d="M20 18v-2a4 4 0 0 0-4-4H4"/>"#),
    ),
    (
        "bot",
        lucide!(
            r#"<path d="M12 8V4H8"/>"#
            r#"<rect width="16" height="12" x="4" y="8" rx="2"/>"#
            r#"<path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>"#
        ),
    ),
    (
        "branch",
        lucide!(
            r#"<line x1="6" x2="6" y1="3" y2="15"/>"#
            r#"<circle cx="18" cy="6" r="3"/>"#
            r#"<circle cx="6" cy="18" r="3"/>"#
            r#"<path d="M18 9a9 9 0 0 1-9 9"/>"#
        ),
    ),
    (
        "git-compare",
        lucide!(
            r#"<circle cx="18" cy="18" r="3"/><circle cx="6" cy="6" r="3"/>"#
            r#"<path d="M13 6h3a2 2 0 0 1 2 2v7"/><path d="M11 18H8a2 2 0 0 1-2-2V9"/>"#
        ),
    ),
    (
        "laptop",
        lucide!(
            r#"<path d="M20 16V7a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v9m16 0H4m16 0 1.28 2.55a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L4 16"/>"#
        ),
    ),
    (
        "git-commit",
        lucide!(
            r#"<circle cx="12" cy="12" r="3"/>"#
            r#"<line x1="3" x2="9" y1="12" y2="12"/><line x1="15" x2="21" y1="12" y2="12"/>"#
        ),
    ),
    (
        "lock",
        lucide!(
            r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/>"#
            r#"<path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
        ),
    ),
    (
        "cloud",
        lucide!(r#"<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/>"#),
    ),
    (
        "cloud-check",
        lucide!(
            r#"<path d="m17 15-5.5 5.5L9 18"/>"#
            r#"<path d="M5 17.743A7 7 0 1 1 15.71 10h1.79a4.5 4.5 0 0 1 1.5 8.742"/>"#
        ),
    ),
    (
        "cloud-off",
        lucide!(
            r#"<path d="m2 2 20 20"/><path d="M5.782 5.782A7 7 0 0 0 9 19h8.5a4.5 4.5 0 0 0 1.307-.193"/>"#
            r#"<path d="M21.532 16.5A4.5 4.5 0 0 0 17.5 10h-1.79A7.008 7.008 0 0 0 10 5.07"/>"#
        ),
    ),
    ("minus", lucide!(r#"<path d="M5 12h14"/>"#)),
    (
        "arrow-right",
        lucide!(r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#),
    ),
    (
        "arrow-left-right",
        lucide!(
            r#"<path d="M8 3 4 7l4 4"/><path d="M4 7h16"/>"#
            r#"<path d="m16 21 4-4-4-4"/><path d="M20 17H4"/>"#
        ),
    ),
    // A comment's secondary buttons keep only these when the diff is narrow (#69).
    (
        "pencil",
        lucide!(
            r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/>"#
            r#"<path d="m15 5 4 4"/>"#
        ),
    ),
    ("check", lucide!(r#"<path d="M20 6 9 17l-5-5"/>"#)),
    (
        "rotate-ccw",
        lucide!(
            r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/>"#
            r#"<path d="M3 3v5h5"/>"#
        ),
    ),
    (
        "trash",
        lucide!(
            r#"<path d="M10 11v6"/><path d="M14 11v6"/>"#
            r#"<path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>"#
            r#"<path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#
        ),
    ),
    (
        "send",
        lucide!(
            r#"<path d="M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z"/>"#
            r#"<path d="m21.854 2.147-10.94 10.939"/>"#
        ),
    ),
    (
        "layers",
        lucide!(
            r#"<path d="m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/>"#
            r#"<path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/>"#
            r#"<path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>"#
        ),
    ),
    // The Code space and a file open in it (the shell, #70).
    (
        "folder",
        lucide!(
            r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
        ),
    ),
    // A group of the menu's pages, open (its folded one is `folder`; the owner, 2026-12-23).
    (
        "folder-open",
        lucide!(
            r#"<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>"#
        ),
    ),
    (
        "file",
        lucide!(
            r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/>"#
            r#"<path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#
        ),
    ),
    // Settings → Keyboard's tools and a clash.
    (
        "command",
        lucide!(
            r#"<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>"#
        ),
    ),
    (
        "dot",
        lucide!(r#"<circle cx="12" cy="12" r="4" fill="black" stroke="none"/>"#),
    ),
    (
        "at-sign",
        lucide!(
            r#"<circle cx="12" cy="12" r="4"/>"#
            r#"<path d="M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8"/>"#
        ),
    ),
    (
        "copy",
        lucide!(
            r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/>"#
            r#"<path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#
        ),
    ),
    (
        "triangle-alert",
        lucide!(
            r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/>"#
            r#"<path d="M12 9v4"/><path d="M12 17h.01"/>"#
        ),
    ),
    (
        "user",
        lucide!(
            r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/>"#
            r#"<circle cx="12" cy="7" r="4"/>"#
        ),
    ),
    (
        "circle-stop",
        lucide!(
            r#"<circle cx="12" cy="12" r="10"/><rect x="9" y="9" width="6" height="6" rx="1"/>"#
        ),
    ),
    (
        "globe",
        lucide!(
            r#"<circle cx="12" cy="12" r="10"/>"#
            r#"<path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>"#
        ),
    ),
];

/// The icons plugins added (`add`), by their whole name, `<owner>/<name>`.
static ADDED: RwLock<Vec<(String, &'static str)>> = RwLock::new(Vec::new());

/// Adds a plugin's own icons, each an SVG (`lucide!`) under `<owner>/<name>` — `owner` the plugin's id, so no two
/// plugins' names meet —, drawn by `icon("<owner>/<name>")` as the kit's are. An icon only one plugin draws is that
/// plugin's: added as it installs, with no change to the SDK. A name already added keeps its first icon.
pub fn add(owner: &str, icons: &[(&str, &'static str)]) {
    let Ok(mut added) = ADDED.write() else {
        return;
    };
    for (name, body) in icons {
        let name = format!("{owner}/{name}");
        if !added.iter().any(|(n, _)| *n == name) {
            added.push((name, body));
        }
    }
}

/// The SVG of the icon `name`: the kit's, or one a plugin added.
fn body(name: &str) -> Option<&'static str> {
    (ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, body)| *body))
    .or_else(|| {
        let added = ADDED.read().ok()?;
        added.iter().find(|(n, _)| n == name).map(|(_, body)| *body)
    })
}

/// The faces an SVG's words are drawn in: the interface's and the code's.
static FACES: OnceLock<[&'static [u8]; 2]> = OnceLock::new();

/// Gives GPUI's SVG renderer the app's own faces: it draws words in the computer's, and in two it asks its assets for.
pub fn set_faces(ui: &'static [u8], code: &'static [u8]) {
    FACES.set([ui, code]).ok();
}

/// Serves the icons, the kit's and the plugins', to GPUI's SVG renderer, and the faces its words are in.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // The two faces the renderer asks for by these names, whatever is in them.
        let face = match path {
            "fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf" => Some(0),
            "fonts/lilex/Lilex-Regular.ttf" => Some(1),
            _ => None,
        };
        if let Some(face) = face {
            return Ok(FACES.get().map(|f| Cow::Borrowed(f[face])));
        }
        let name = path
            .strip_prefix("icons/")
            .and_then(|p| p.strip_suffix(".svg"));
        Ok(name
            .and_then(body)
            .map(|body| Cow::Borrowed(body.as_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<String> = ICONS.iter().map(|(n, _)| (*n).to_owned()).collect();
        if let Ok(added) = ADDED.read() {
            names.extend(added.iter().map(|(n, _)| n.clone()));
        }
        Ok(names
            .into_iter()
            .map(|n| format!("icons/{n}.svg").into())
            .collect())
    }
}

/// An 18 px icon, the kit's or a plugin's own (`add`); set its colour on the icon itself (an svg takes none from its
/// parent).
pub fn icon(name: &'static str) -> Svg {
    // A plugin's icon (`<owner>/<name>`) is there only while its plugin is: a notice it left may outlive it.
    debug_assert!(
        body(name).is_some() || name.contains('/'),
        "unknown icon {name}"
    );
    // An svg takes no colour from its parent: without its own it draws nothing (the Inbox's Source ▾ was blank). The
    // muted ink unless the caller sets another.
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(18.))
        .flex_none()
        .text_color(super::theme::muted())
}

thread_local! {
    static LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` with the icons it colours through `lit_or` drawn in the text's colour: the folded menu's square of the
/// page on screen (The Design's `.ri.on`, the owner, 2026-12-19). An svg takes no colour from its parent, so the
/// row's owner colours it, told here.
pub fn lit<R>(on: bool, f: impl FnOnce() -> R) -> R {
    let was = LIT.with(|l| l.replace(on));
    let out = f();
    LIT.with(|l| l.set(was));
    out
}

/// `color`, or the text's colour inside `lit(true, …)`.
pub fn lit_or(color: gpui::Rgba) -> gpui::Rgba {
    if LIT.with(std::cell::Cell::get) {
        super::theme::text()
    } else {
        color
    }
}

/// The icon of the file at `path` (from the repository's root), in colour, `size` square
/// (#95, `crate::file_icons`).
pub fn file_icon(path: &str, size: f32) -> gpui::AnyElement {
    typed(crate::file_icons::file(path, !super::theme::light()), size)
}

/// The icon of the folder at `path`.
pub fn folder_icon(path: &str, size: f32) -> gpui::AnyElement {
    typed(
        crate::file_icons::folder_icon(path, !super::theme::light()),
        size,
    )
}

fn typed(image: Option<std::sync::Arc<gpui::Image>>, size: f32) -> gpui::AnyElement {
    match image {
        Some(image) => gpui::img(image)
            .size(px(size))
            .flex_none()
            .into_any_element(),
        None => icon("file").size(px(size)).into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_served_as_an_svg() {
        for (name, _) in ICONS {
            let body = Icons.load(&format!("icons/{name}.svg")).unwrap().unwrap();
            let text = std::str::from_utf8(&body).unwrap();
            assert!(
                text.starts_with("<svg") && text.ends_with("</svg>"),
                "{name}"
            );
        }
        assert!(Icons.load("icons/nope.svg").unwrap().is_none());
    }

    #[test]
    fn a_plugins_icon_is_served_under_its_owner() {
        add("greeter", &[("wave", lucide!(r#"<path d="M2 12h20"/>"#))]);
        let body = Icons.load("icons/greeter/wave.svg").unwrap().unwrap();
        assert!(std::str::from_utf8(&body).unwrap().contains("M2 12h20"));
        // The first icon of a name stays.
        add("greeter", &[("wave", lucide!(r#"<path d="M0 0"/>"#))]);
        let body = Icons.load("icons/greeter/wave.svg").unwrap().unwrap();
        assert!(std::str::from_utf8(&body).unwrap().contains("M2 12h20"));
        assert!(Icons.load("icons/wave.svg").unwrap().is_none());
        assert!(
            Icons
                .list("")
                .unwrap()
                .iter()
                .any(|p| p.as_ref() == "icons/greeter/wave.svg")
        );
    }

    #[test]
    fn the_laptop_and_the_compare_are_in_the_kit() {
        for name in ["laptop", "git-compare", "circle-dot"] {
            assert!(ICONS.iter().any(|(n, _)| *n == name), "{name}");
            assert!(Icons.load(&format!("icons/{name}.svg")).unwrap().is_some());
        }
    }
}
