//! The gallery's page: every case's picture by its scene, its axes' values under it; after a check, what changed
//! first, with the accepted picture and the diff beside the new one. A plain HTML file over the PNGs, opened in a
//! browser.

use crate::compare::Verdict;
use std::fmt::Write as _;
use std::path::Path;

pub struct Entry {
    pub id: String,
    pub scene: &'static str,
    pub about: &'static str,
    pub values: Vec<(&'static str, &'static str)>,
    /// Paths relative to the page.
    pub png: Option<String>,
    pub accepted: Option<String>,
    pub diff: Option<String>,
    pub verdict: Option<Verdict>,
    pub why: Option<String>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const STYLE: &str = "
:root { color-scheme: dark; --bg: #1e2127; --panel: #262a31; --line: #3a3f4b; --text: #d7dae0; --muted: #8b919c;
  --changed: #e5765c; --new: #61afef; --same: #7fb069; }
* { box-sizing: border-box; }
body { margin: 0; font: 13px/1.45 -apple-system, BlinkMacSystemFont, sans-serif; background: var(--bg); color: var(--text); }
header { position: sticky; top: 0; z-index: 1; display: flex; gap: 16px; align-items: center; padding: 10px 20px;
  background: var(--panel); border-bottom: 1px solid var(--line); }
header h1 { font-size: 15px; margin: 0; }
header input { flex: 1; max-width: 360px; padding: 5px 9px; border-radius: 6px; border: 1px solid var(--line);
  background: var(--bg); color: var(--text); }
.count { color: var(--muted); }
nav { padding: 8px 20px; display: flex; flex-wrap: wrap; gap: 6px; border-bottom: 1px solid var(--line); }
nav a { color: var(--muted); text-decoration: none; padding: 2px 8px; border-radius: 10px; background: var(--panel); }
nav a:hover { color: var(--text); }
section { padding: 14px 20px 4px; }
section h2 { font-size: 14px; margin: 0 0 2px; }
section p { margin: 0 0 10px; color: var(--muted); }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 14px; }
figure { margin: 0; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; overflow: hidden; }
figure.changed { border-color: var(--changed); } figure.new { border-color: var(--new); }
figure img { display: block; width: 100%; height: auto; cursor: zoom-in; }
figure .trio { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 2px; }
figcaption { display: flex; flex-wrap: wrap; gap: 4px 6px; padding: 6px 8px; align-items: center; }
.v { padding: 1px 6px; border-radius: 4px; background: var(--bg); color: var(--muted); font-size: 12px; }
.tag { margin-left: auto; font-size: 12px; font-weight: 600; }
.tag.changed { color: var(--changed); } .tag.new { color: var(--new); } .tag.same { color: var(--same); }
.why { padding: 8px; color: var(--changed); font-family: ui-monospace, monospace; font-size: 12px; white-space: pre-wrap; }
#zoom { position: fixed; inset: 0; background: rgba(0,0,0,.85); display: none; align-items: center; justify-content: center; z-index: 2; }
#zoom img { max-width: 96vw; max-height: 96vh; }
";

const SCRIPT: &str = "
const zoom = document.getElementById('zoom');
document.querySelectorAll('figure img').forEach(i => i.onclick = () => {
  zoom.firstElementChild.src = i.src; zoom.style.display = 'flex'; });
zoom.onclick = () => zoom.style.display = 'none';
const box = document.getElementById('filter');
box.oninput = () => { const w = box.value.toLowerCase().split(/\\s+/).filter(Boolean);
  document.querySelectorAll('figure').forEach(f => f.style.display =
    w.every(x => f.dataset.words.includes(x)) ? '' : 'none');
  document.querySelectorAll('section').forEach(s => s.style.display =
    [...s.querySelectorAll('figure')].some(f => f.style.display !== 'none') ? '' : 'none'); };
";

fn tag(v: &Option<Verdict>) -> (&'static str, String) {
    match v {
        None => ("", String::new()),
        Some(Verdict::Same) => ("same", "same".into()),
        Some(Verdict::New) => ("new", "new".into()),
        Some(Verdict::Changed(n)) => ("changed", format!("{n} px changed")),
        Some(Verdict::Resized) => ("changed", "resized".into()),
    }
}

/// Writes the page for `entries` to `file`, what changed first.
pub fn write(file: &Path, title: &str, entries: &[Entry]) -> std::io::Result<()> {
    let mut scenes: Vec<&'static str> = Vec::new();
    for e in entries {
        if !scenes.contains(&e.scene) {
            scenes.push(e.scene);
        }
    }
    let changed = |e: &Entry| {
        matches!(
            e.verdict,
            Some(Verdict::Changed(_) | Verdict::Resized | Verdict::New)
        ) || e.why.is_some()
    };
    scenes.sort_by_key(|s| !entries.iter().any(|e| e.scene == *s && changed(e)));
    let mut html = String::new();
    let _ = write!(
        html,
        "<!doctype html><meta charset=utf-8><title>{t}</title><style>{STYLE}</style><header><h1>{t}</h1>\
         <input id=filter placeholder='Filter: words of a scene or a value'><span class=count>{n} pictures · {c} changed or new</span></header><nav>",
        t = esc(title),
        n = entries.len(),
        c = entries.iter().filter(|e| changed(e)).count(),
    );
    for s in &scenes {
        let _ = write!(html, "<a href='#{}'>{}</a>", esc(s), esc(s));
    }
    html.push_str("</nav>");
    for s in &scenes {
        let mine: Vec<&Entry> = entries.iter().filter(|e| e.scene == *s).collect();
        let about = mine.first().map_or("", |e| e.about);
        let _ = write!(
            html,
            "<section id='{}'><h2>{}</h2><p>{}</p><div class=grid>",
            esc(s),
            esc(s),
            esc(about)
        );
        for e in mine {
            let (class, words) = tag(&e.verdict);
            let search = format!(
                "{} {} {}",
                e.scene,
                e.values
                    .iter()
                    .map(|(_, v)| *v)
                    .collect::<Vec<_>>()
                    .join(" "),
                class
            )
            .to_lowercase();
            let _ = write!(
                html,
                "<figure class='{class}' data-words='{}'>",
                esc(&search)
            );
            match (&e.png, &e.accepted, &e.diff) {
                (Some(png), Some(acc), Some(diff)) if class == "changed" => {
                    let _ = write!(
                        html,
                        "<div class=trio><img loading=lazy src='{}' title=accepted><img loading=lazy src='{}' title=new><img loading=lazy src='{}' title=diff></div>",
                        esc(acc),
                        esc(png),
                        esc(diff)
                    );
                }
                (Some(png), _, _) => {
                    let _ = write!(
                        html,
                        "<img loading=lazy src='{}' title='{}'>",
                        esc(png),
                        esc(&e.id)
                    );
                }
                (None, _, _) => {}
            }
            if let Some(why) = &e.why {
                let _ = write!(html, "<div class=why>{}</div>", esc(why));
            }
            html.push_str("<figcaption>");
            for (axis, value) in &e.values {
                let _ = write!(
                    html,
                    "<span class=v title='{}'>{}</span>",
                    esc(axis),
                    esc(value)
                );
            }
            if !words.is_empty() {
                let _ = write!(html, "<span class='tag {class}'>{}</span>", esc(&words));
            }
            html.push_str("</figcaption></figure>");
        }
        html.push_str("</div></section>");
    }
    let _ = write!(html, "<div id=zoom><img></div><script>{SCRIPT}</script>");
    std::fs::write(file, html)
}
