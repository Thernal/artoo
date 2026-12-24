//! A discussion of the request open, drawn under its line: a frame a chevron folds (folded, one row), the notes on a
//! timeline — their reactions, the hover bar, Edit and Delete on one's own —, and the reply row (Reply… and Resolve,
//! or the reply's box); and a pending comment (`render_draft`). On its way to the host one is faded and takes no
//! action until it has an id (#139). What the tab keeps comes in its look; a click asks it an event.

use crate::reactions::Hovered;
use crate::requests::{Act, Acts, Requests};
use crate::waiting::{FADED, is_temp, is_temp_thread};
use artoo_core::markdown as text;
use artoo_requests_api::Suggestion;
use artoo_ui_kit::discussion::{self, Kind, Source, icon_button};
use artoo_ui_kit::format;
use artoo_ui_kit::hover::{self, CutInTip, Hover};
use artoo_ui_kit::markdown;
use artoo_ui_kit::{ROW_RADIUS, keys, px, theme, words};
use gpui::{AnyElement, App, ClickEvent, Entity, SharedString, div, prelude::*};

use crate::cards::{EDGE, Folded, NEXT};
pub use artoo_requests_api::{DraftEvent, DraftLook, OnDraft, OnThread, ThreadEvent, ThreadLook};

/// Where an open discussion's notes start: at the card's padding, no fold chevron before them (Design's `.thread`).
pub(crate) const GUTTER: f32 = 0.;
/// A card's parts from its edge.
const PAD: f32 = 14.;
/// Discussion `ix` of the request open, as `look` says, `requests` its entity.
pub fn render_thread(
    requests: &Entity<Requests>,
    ix: usize,
    look: ThreadLook,
    acts: Acts,
    on: OnThread,
    cx: &App,
) -> AnyElement {
    // A picture clicked opens the request's images whole (#211).
    let look = ThreadLook {
        selecting: crate::images::viewing(requests, look.selecting, cx),
        ..look
    };
    let rq = requests.read(cx);
    let Some(t) = rq.threads.get(ix) else {
        return div().into_any_element();
    };
    let ThreadLook {
        indent,
        open,
        focused,
        tight,
        ..
    } = look;
    // On its way to the host: faded, and nothing to act on until it has an id (#139).
    let waits = rq.thread_waits(&t.id);
    let sending = is_temp_thread(&t.id);
    let can_act = look.target && !sending;
    // What became of its line, as notes after its own (the owner, 2026-11-27).
    let history = rq.render_history(ix, look.latest, acts.clone());
    let first = &t.notes[0];
    // What a suggested change in one of its notes replaces: the lines of its file the fence counts from its own.
    let replaced = |lang: &str| -> Vec<String> {
        let (Some(path), Some(line)) = (t.path.as_deref(), t.new_line) else {
            return Vec::new();
        };
        let Some((from, to)) = text::suggestion_lines(lang, line) else {
            return Vec::new();
        };
        (from..=to)
            .map_while(|n| (look.line_text)(path, n))
            .collect()
    };
    // Under a suggested change on an open request: Apply, Add to the batch (Design round 70 D1). Only where the lines
    // it replaces are known: they are what Apply checks the file still reads.
    let request = rq.current.and_then(|iid| rq.find(iid));
    let foot = |lang: &str, put: &str| -> Option<AnyElement> {
        let m = request.filter(|m| m.state == artoo_hosts_api::MrState::Opened)?;
        let (path, line) = (t.path.clone()?, t.new_line?);
        let (from, to) = text::suggestion_lines(lang, line)?;
        let was = replaced(lang);
        if was.len() != (to - from + 1) as usize {
            return None;
        }
        let suggestion = Suggestion {
            iid: m.iid,
            branch: m.source.clone(),
            thread: t.id.clone(),
            path,
            from,
            to,
            was,
            lines: put.lines().map(str::to_owned).collect(),
        };
        Some(suggestion_foot(
            suggestion,
            &rq.batch,
            requests.downgrade(),
            acts.clone(),
        ))
    };
    let author = request.map(|m| m.author.clone());
    // Folded, its first note stays as it is, its words one line; the rest folds away under it (the owner, 2026-12-24).
    let mark = format!("thread-{ix}");
    let folded = Folded {
        open,
        moving: look.moving,
        mark: &mark,
        draw: look.fold,
        heights: &rq.page.folding.heights,
    };
    // What the folded one says at its line's end: how many answered, resolved or not, what waits on the host.
    let facts = || {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .children(crate::cards::replies(t.notes.len() - 1))
            .children(t.resolvable.then(|| {
                discussion::state(t.resolved)
                    .when(waits.is_some() && !sending, |s| s.opacity(FADED))
            }))
            .children(
                waits
                    .filter(|_| !sending)
                    .map(|word| div().flex_none().text_color(theme::muted()).child(word)),
            )
    };
    // Its first line of words; a long hover reads its start (X59).
    let line = || {
        let text = text::plain(&first.body);
        let start: SharedString = match text.char_indices().nth(280) {
            Some((at, _)) => format!("{}…", &text[..at]),
            None => text,
        }
        .into();
        div().child(
            div()
                .id(("thread-line", ix))
                .min_w_0()
                .cut_in_tip()
                .child(format::one_line(&first.body, look.rich))
                .tip(start),
        )
    };
    let mut editing = look.editing;
    let notes: Vec<AnyElement> = t
        .notes
        .iter()
        .enumerate()
        .take(if open || look.moving {
            t.notes.len()
        } else {
            1
        })
        .map(|(n, note)| {
            let edit_box = editing
                .take_if(|(id, _)| *id == note.id)
                .map(|(_, edit_box)| edit_box);
            let own = rq.login.as_deref() == Some(note.login.as_str());
            // Waiting on the host: faded, its time saying what for; a new one takes no actions.
            let (time, note_waits) = rq.note_time(note.id, note.created);
            // Changed after it was written: `20 min ago · edited` (#199).
            let time = if note.edited && !note_waits {
                format!("{time} · edited")
            } else {
                time
            };
            let can_act = can_act && !is_temp(note.id);
            let editable = can_act && !look.composing && own && !note_waits;
            let pills = rq.reaction_pills(note.id, look.marks, acts.clone());
            // Edit and Delete on one's own note sit in its hover bar, beside ☺+ (#199): shown while it is pointed
            // at, while `e` would edit it, or while its delete asks.
            let reveal = look.hovered == Some(note.id)
                || (focused && look.mine == Some(note.id))
                || look.confirm == Some(note.id);
            let at = Hovered {
                thread: ix,
                note: note.id,
                author: note.login.clone(),
                hovered: look.hovered == Some(note.id),
                github: look.github,
            };
            let bar = (can_act && open)
                .then(|| rq.hover_bar(at, requests.downgrade(), acts.clone()))
                .flatten();
            let note_id = note.id;
            let note_el = discussion::note(
                &note.author,
                own,
                (author.as_deref() == Some(note.author.as_str())).then_some("Author"),
                time,
                {
                    let full = || {
                        div()
                            .child(match edit_box {
                                Some(edit_box) => edit_box,
                                None => markdown::body_suggesting(
                                    &note.body,
                                    look.rich,
                                    format!("md-note-{ix}-{n}"),
                                    look.link_base,
                                    Some(look.selecting.clone()),
                                    &replaced,
                                    Some(&foot),
                                    cx,
                                ),
                            })
                            .children(pills)
                            .into_any_element()
                    };
                    match n {
                        0 => folded
                            .words(&format!("thread-{ix}"), &note.body, line(), full())
                            .into_any_element(),
                        _ => full(),
                    }
                },
                (bar.is_some() || (editable && reveal) || n == 0).then(|| {
                    // `e` edits the last of one's notes in the discussion with the keyboard.
                    let key = (focused && look.mine == Some(note_id)).then_some("e");
                    let (edit, more, fold) = (on.clone(), on.clone(), on.clone());
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .children(
                            (n == 0)
                                .then(|| folded.shut(format!("thread-facts-{ix}"), facts()))
                                .flatten(),
                        )
                        .children(bar)
                        .children((editable && reveal).then(|| {
                            icon_button(
                                ("edit-note", note_id as usize),
                                "pencil",
                                "Edit",
                                key,
                                None,
                                Kind::Quiet,
                                tight,
                            )
                            .h(px(22.))
                            .px(px(6.))
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                edit(ThreadEvent::Edit(note_id), cx);
                            })
                        }))
                        // One's own note goes from GitLab too, after a confirm (#76).
                        .children((editable && reveal).then(|| {
                            delete_button(note_id, look.confirm == Some(note_id), tight, on.clone())
                        }))
                        // The first note holds the discussion's ⋯ (Design's note): the menu its right click opens.
                        .children((n == 0).then(|| {
                            artoo_ui_kit::components::icon_button(
                                ("note-more", note_id as usize),
                                "ellipsis",
                                artoo_ui_kit::components::Size::Inner,
                            )
                            .tip("More")
                            .on_click(move |e: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                more(
                                    ThreadEvent::Menu {
                                        note: note_id,
                                        at: e.position(),
                                    },
                                    cx,
                                );
                            })
                        }))
                        // The chevron that folds it, in one place folded or open.
                        .children((n == 0).then(|| {
                            crate::cards::fold_button(
                                ("thread-fold", ix),
                                open,
                                focused.then_some("O"),
                            )
                            .on_click(move |e: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                // A double click turns it once, as one click does.
                                if e.click_count() < 2 {
                                    fold(ThreadEvent::Fold(!open), cx);
                                }
                            })
                        }))
                        .into_any_element()
                }),
                (!own).then(|| ((look.card)(&note.author, &note.login), note.created)),
            );
            // Hovering a note shows its reaction bar; a right click, its menu.
            let (hover, menu) = (on.clone(), on.clone());
            div()
                .id(("note-hover", note_id as usize))
                .relative()
                .pl(px(GUTTER))
                .when(n > 0, |s| s.pt(px(NEXT)))
                .when(note_waits && !sending, |s| s.opacity(FADED))
                .child(note_el.pb(px(EDGE)))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    move |e: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        menu(
                            ThreadEvent::Menu {
                                note: note_id,
                                at: e.position,
                            },
                            cx,
                        )
                    },
                )
                .on_hover(move |hovered: &bool, _, cx| {
                    hover(
                        ThreadEvent::Hover {
                            note: note_id,
                            on: *hovered,
                        },
                        cx,
                    )
                })
                .into_any_element()
        })
        .collect();
    // Replying: the box opens where "Reply…" was, inside the discussion.
    // The reply row, on the notes' text column: one input — closed, one line with Resolve beside it; open, grown
    // inside its own outline.
    let reply_row = match look.replying {
        Some(editor) => editor.map(|editor| {
            let me = rq.login.as_deref().unwrap_or("you");
            div().child(crate::cards::reply_open(me, editor))
        }),
        None => can_act.then(|| {
            let (reply, resolve) = (on.clone(), on.clone());
            // Design's `.reply`: under a rule across the card, your face, a quiet Reply…, Resolve as a plain button.
            div()
                .pl(px(PAD))
                .pr(px(8.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_t_1()
                .border_color(theme::island_border())
                .child(discussion::avatar(
                    rq.login.as_deref().unwrap_or("you"),
                    true,
                    18.,
                ))
                .child(
                    div()
                        .id(("thread-reply", ix))
                        .flex_1()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .text_color(theme::faint())
                        .cursor_text()
                        .child(div().flex_1().child("Reply…"))
                        // Keys show on the ringed discussion alone (#191): the others' act by click.
                        .children((!tight && focused).then(|| keys::caps("r", keys::On::Plain)))
                        .on_click(move |_, _, cx| reply(ThreadEvent::Reply, cx)),
                )
                // A resolve on its way says so here: an open discussion has no head.
                .children(
                    waits
                        .filter(|_| !sending)
                        .map(|word| div().flex_none().text_color(theme::muted()).child(word)),
                )
                .children(t.resolvable.then(|| {
                    let (icon, label) = if t.resolved {
                        ("rotate-ccw", "Reopen")
                    } else {
                        ("check", "Resolve")
                    };
                    artoo_ui_kit::components::button_with(
                        ("thread-resolve", ix),
                        artoo_ui_kit::components::Kind::Outlined,
                        artoo_ui_kit::components::Size::Bar,
                        Some(icon),
                        label,
                    )
                    .children(focused.then(|| keys::caps("x", keys::On::Plain)))
                    .on_click(move |_, _, cx| resolve(ThreadEvent::Resolve, cx))
                }))
        }),
    };
    let (pick, unfold) = (on.clone(), on);
    let mut notes = notes.into_iter();
    let head = notes.next();
    // The code's history closes with the room a note has under it.
    let told = history.len();
    let rest = || {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(PAD))
                    .flex()
                    .flex_col()
                    .children(notes)
                    .children(history.into_iter().enumerate().map(|(n, note)| {
                        div()
                            .pt(px(if n == 0 { NEXT } else { EDGE }))
                            .when(n + 1 == told, |s| s.pb(px(EDGE - NEXT)))
                            .child(note)
                    })),
            )
            .children(reply_row)
            .into_any_element()
    };
    div()
        .w_full()
        .pl(px(indent))
        .pr(px(12.))
        .pt(px(10.))
        .pb(px(12.))
        .child(
            // Each part keeps its own 14 from the edge: what folds is cut at its own box, and the reply's rule runs
            // across the card.
            discussion::frame(Source::GitLab, focused)
                .px(px(0.))
                .id(("thread", ix))
                .when(sending, |s| s.opacity(FADED))
                .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                    pick(ThreadEvent::Pick, cx)
                })
                // Folded, a click anywhere opens it.
                .when(!open, |s| {
                    s.cursor_pointer().on_click(move |e: &ClickEvent, _, cx| {
                        if e.click_count() < 2 {
                            unfold(ThreadEvent::Fold(true), cx);
                        }
                    })
                })
                .children(head.map(|head| div().px(px(PAD)).child(head)))
                // Built only while it shows: a folded one draws no other notes.
                .children(folded.rest(&format!("thread-{ix}"), rest)),
        )
        .into_any_element()
}

/// Delete on one's own note `note`; `asking`, "Delete on GitLab?" with Delete and Cancel (#76).
fn delete_button(note: u64, asking: bool, tight: bool, on: OnThread) -> AnyElement {
    if !asking {
        return icon_button(
            ("delete-note", note as usize),
            "trash",
            "Delete",
            None,
            None,
            // A trash is the danger's, everywhere (the owner, 2026-11-27).
            Kind::Danger,
            tight,
        )
        .h(px(22.))
        .px(px(6.))
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on(ThreadEvent::AskDelete(note), cx);
        })
        .into_any_element();
    }
    let (yes, no) = (on.clone(), on);
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .child(
            div()
                .text_color(theme::removed())
                .child(words::say("Delete on GitLab?").into_owned()),
        )
        .child(
            icon_button(
                ("delete-note-yes", note as usize),
                "trash",
                "Delete",
                None,
                None,
                Kind::Danger,
                false,
            )
            .h(px(22.))
            .px(px(6.))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                yes(ThreadEvent::Delete(note), cx);
            }),
        )
        .child(
            div()
                .id(("delete-note-no", note as usize))
                .px(px(6.))
                .h(px(22.))
                .flex()
                .items_center()
                .rounded(px(ROW_RADIUS))
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()))
                .child("Cancel")
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    no(ThreadEvent::KeepNote, cx);
                }),
        )
        .into_any_element()
}

/// Pending comment `ix` of the request open: a dashed frame, only its author sees it until the review is
/// submitted.
pub fn render_draft(
    rq: &Requests,
    ix: usize,
    look: DraftLook,
    on: OnDraft,
    cx: &App,
) -> AnyElement {
    let Some(d) = rq.drafts.get(ix) else {
        return div().into_any_element();
    };
    let id = d.id;
    let (delete, raw, edit, send) = (on.clone(), on.clone(), on.clone(), on);
    let editing = look.edit.is_some();
    // Waiting on the host: faded, saying what for, nothing to act on (#139).
    let waits = rq.draft_waits(id);
    let acts = waits.is_none() && !is_temp(id) && !editing;
    let one = look.one;
    // GitHub publishes a pending comment only with its review: there it says so (#138).
    let send = icon_button(
        ("draft-send", ix),
        "send",
        "Send this now",
        None,
        Some(if one {
            "Publishes this comment alone; the others stay pending"
        } else {
            "GitHub sends a pending comment only with its review: Submit review sends it"
        }),
        Kind::Plain,
        look.tight,
    )
    .h(px(24.))
    .px(px(8.))
    .map(|b| {
        if one {
            b.on_click(move |_, _, cx| send(DraftEvent::Send, cx))
        } else {
            b.opacity(0.45).cursor_default()
        }
    });
    let bar = discussion::bar(("draft-bar", ix), true)
        .cursor_default()
        .child(discussion::source_pill(Source::Pending))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                // A reply says whose discussion it goes into (#166).
                .children(
                    rq.draft_thread(d)
                        .and_then(|t| rq.threads[t].notes.first())
                        .map(|n| hover::cut("draft-reply", format!("· a reply to {}", n.author))),
                )
                // An agent's says who wrote it (#150).
                .children(
                    look.agent
                        .map(|agent| hover::cut("draft-agent", format!("· {agent} wrote it"))),
                ),
        )
        .children(markdown::has_markdown(&d.body).then(|| {
            discussion::rich_switch(("draft-rich", ix), look.rich)
                .on_click(move |_, _, cx| raw(DraftEvent::ToggleRich, cx))
        }))
        // It can be written again before the review is sent (#200).
        .children(acts.then(|| {
            icon_button(
                ("draft-edit", ix),
                "pencil",
                "Edit",
                None,
                None,
                if look.tight { Kind::Quiet } else { Kind::Plain },
                look.tight,
            )
            .h(px(24.))
            .px(px(8.))
            .on_click(move |_, _, cx| edit(DraftEvent::Edit, cx))
        }))
        .children(acts.then_some(send))
        .children(acts.then(|| {
            icon_button(
                ("draft-delete", ix),
                "trash",
                "Delete",
                None,
                None,
                Kind::Danger,
                look.tight,
            )
            .h(px(24.))
            .px(px(8.))
            .on_click(move |_, _, cx| delete(DraftEvent::Delete, cx))
        }));
    div()
        .w_full()
        .pl(px(look.indent))
        .pr(px(12.))
        .pt(px(10.))
        .pb(px(12.))
        .child(
            discussion::frame(Source::Pending, look.focused)
                .when(waits.is_some(), |s| s.opacity(FADED))
                .child(bar)
                .children(look.edit.map(|e| div().px(px(10.)).pb(px(8.)).child(e)))
                .when(!editing, |s| {
                    s.child(div().child(discussion::note(
                        look.me,
                        true,
                        None,
                        waits.unwrap_or_default().to_owned(),
                        markdown::body(
                            &d.body,
                            look.rich,
                            format!("md-draft-{ix}"),
                            look.link_base,
                            Some(look.selecting),
                            cx,
                        ),
                        None,
                        None,
                    )))
                }),
        )
        .into_any_element()
}

/// A suggested change's foot (Design round 70 D1): Apply commits it on the request's branch; Add to batch collects it
/// with others, which then land as one commit from here. Every one a button, Apply the filled one, what each does in its
/// tooltip (the owner, 2026-12-20).
fn suggestion_foot(
    s: Suggestion,
    batch: &[Suggestion],
    requests: gpui::WeakEntity<Requests>,
    acts: Acts,
) -> AnyElement {
    use artoo_ui_kit::components::{Kind, Size, button_with};
    let inside = batch.contains(&s);
    let mine: Vec<Suggestion> = batch.iter().filter(|b| b.iid == s.iid).cloned().collect();
    let key: SharedString = format!("{}:{}:{}:{}", s.thread, s.path, s.from, s.to).into();
    let apply_tip = format!("Commit it on {}", s.branch);
    let batch_tip = format!("Commit the batch on {} as one commit", s.branch);
    let (apply, toggle) = (s.clone(), s);
    let apply_acts = acts.clone();
    let batch_rq = requests.clone();
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(8.))
        .border_t_1()
        .border_color(theme::island_border())
        .font_family(theme::ui_font())
        .child(
            button_with(
                gpui::ElementId::Name(format!("suggestion-apply-{key}").into()),
                Kind::Primary,
                Size::Bar,
                None,
                "Apply",
            )
            .tip(apply_tip)
            .on_click(move |_: &ClickEvent, _, cx| {
                cx.stop_propagation();
                apply_acts(Act::ApplySuggestions(vec![apply.clone()]), cx)
            }),
        )
        .child(
            button_with(
                gpui::ElementId::Name(format!("suggestion-batch-{key}").into()),
                Kind::Outlined,
                Size::Bar,
                inside.then_some("check"),
                if inside { "In batch" } else { "Add to batch" },
            )
            .tip(if inside {
                "Take it out of the batch"
            } else {
                "Collect it with others: the batch lands as one commit"
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let toggle = toggle.clone();
                requests
                    .update(cx, |rq, cx| {
                        match rq.batch.iter().position(|b| *b == toggle) {
                            Some(at) => drop(rq.batch.remove(at)),
                            None => rq.batch.push(toggle),
                        }
                        cx.notify();
                    })
                    .ok();
            }),
        )
        .children((!mine.is_empty()).then(|| {
            button_with(
                gpui::ElementId::Name(format!("suggestion-commit-{key}").into()),
                Kind::Outlined,
                Size::Bar,
                None,
                &format!("Commit batch \u{b7} {}", mine.len()),
            )
            .tip(batch_tip)
            .on_click(move |_: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let items = mine.clone();
                batch_rq
                    .update(cx, |rq, _| rq.batch.retain(|b| !items.contains(b)))
                    .ok();
                acts(Act::ApplySuggestions(items), cx)
            })
        }))
        .into_any_element()
}
