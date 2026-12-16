//! The Inbox's rows snoozed (Design round 73 B1, H): hidden until a time, then listed again unread. Kept for the whole
//! app by their keys, as `parts_done` keeps the rows done; read from disk once, when the first tab starts; written in
//! the background on each change. A timer draws the windows again when the soonest wakes.

use gpui::{App, Global};

/// A row snoozed: its key, and when it is listed again.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Snooze {
    /// The row's key: a notice's, an agent's answer's, a part's row's.
    pub key: String,
    /// When it comes back, Unix seconds.
    pub until: i64,
}

/// The rows snoozed, those still asleep.
#[derive(Default)]
struct Kept(Vec<Snooze>);

impl Global for Kept {}

/// The key the file keeps them under: one list for the app.
const KEY: &str = "snoozed";

/// Read from disk, once; the timer set for the soonest.
pub fn load(cx: &mut App) {
    if cx.has_global::<Kept>() {
        return;
    }
    let now = artoo_ui_kit::format::now();
    let rows = crate::disk::read::<Snooze>(crate::disk::SNOOZED_FILE, KEY)
        .map(|(_, rows)| awake_dropped(rows, now))
        .unwrap_or_default();
    cx.set_global(Kept(rows));
    wake_later(cx);
}

/// Whether row `key` is asleep now.
pub fn is_snoozed(key: &str, cx: &App) -> bool {
    let now = artoo_ui_kit::format::now();
    cx.try_global::<Kept>()
        .is_some_and(|k| k.0.iter().any(|s| s.key == key && s.until > now))
}

/// Row `key` snoozed until `until`.
pub fn snooze(key: String, until: i64, cx: &mut App) {
    let now = artoo_ui_kit::format::now();
    let mut rows = all(cx);
    rows.retain(|s| s.key != key);
    rows.push(Snooze { key, until });
    keep(awake_dropped(rows, now), now, cx);
}

/// Row `key` listed again now (its toast's Undo).
pub fn wake(key: &str, cx: &mut App) {
    let now = artoo_ui_kit::format::now();
    let mut rows = all(cx);
    rows.retain(|s| s.key != key);
    keep(rows, now, cx);
}

fn all(cx: &App) -> Vec<Snooze> {
    cx.try_global::<Kept>()
        .map(|k| k.0.clone())
        .unwrap_or_default()
}

/// `rows` without those awake at `now`.
fn awake_dropped(rows: Vec<Snooze>, now: i64) -> Vec<Snooze> {
    rows.into_iter().filter(|s| s.until > now).collect()
}

/// `rows` are the ones asleep: kept, every window drawn again, written in the background, the timer set anew.
fn keep(rows: Vec<Snooze>, at: i64, cx: &mut App) {
    cx.set_global(Kept(rows.clone()));
    cx.refresh_windows();
    cx.background_executor()
        .spawn(async move { crate::disk::write(crate::disk::SNOOZED_FILE, KEY, at, &rows) })
        .detach();
    wake_later(cx);
}

/// When the soonest row wakes, the windows are drawn again (it is listed, unread) and the next one waited for.
fn wake_later(cx: &mut App) {
    let now = artoo_ui_kit::format::now();
    let Some(soonest) = all(cx).iter().map(|s| s.until).min() else {
        return;
    };
    let wait = std::time::Duration::from_secs((soonest - now).max(1) as u64);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(wait).await;
        cx.update(|cx| {
            let now = artoo_ui_kit::format::now();
            // Another snooze set its own timer since; the one that finds nothing awake does nothing.
            let rows = all(cx);
            if rows.iter().any(|s| s.until <= now) {
                cx.set_global(Kept(awake_dropped(rows, now)));
                cx.refresh_windows();
                wake_later(cx);
            }
        });
    })
    .detach();
}

/// The times a row may sleep to, as Snooze's menu offers them (Linear's and Gmail's): later today (three hours on),
/// tomorrow at nine, next Monday at nine — local times, as Unix seconds.
pub fn choices(now: i64) -> [(&'static str, i64); 3] {
    let offset = artoo_ui_kit::format::local_offset(now);
    let day = (now + offset).div_euclid(86400);
    let nine = |day: i64| day * 86400 + 9 * 3600 - offset;
    // 1970-01-01 was a Thursday: Monday is 0 here.
    let weekday = (day + 3).rem_euclid(7);
    [
        ("Later today", now + 3 * 3600),
        ("Tomorrow", nine(day + 1)),
        ("Next week", nine(day + 7 - weekday)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_are_later_today_tomorrow_at_nine_and_next_monday_at_nine() {
        // Noon of day 20 000 (Friday, 2024-10-04) in local time.
        let noon = 20_000 * 86400 + 43200;
        let now = noon - artoo_ui_kit::format::local_offset(noon);
        let [later, tomorrow, week] = choices(now);
        assert_eq!(later, ("Later today", now + 3 * 3600));
        assert_eq!(tomorrow.1 - now, 21 * 3600);
        // Friday noon to Monday nine: two days and 21 hours.
        assert_eq!(week.1 - now, 2 * 86400 + 21 * 3600);
    }

    #[test]
    fn rows_awake_are_dropped() {
        let rows = vec![
            Snooze {
                key: "a".into(),
                until: 10,
            },
            Snooze {
                key: "b".into(),
                until: 30,
            },
        ];
        let kept = awake_dropped(rows, 20);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].key, "b");
    }
}
