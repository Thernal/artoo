//! N and P scroll to the change they go to, they do not jump there (the owner, 2026-12-29). A list knows only the heights
//! of the rows it has drawn, so a glide is not one length walked in time: at each frame it goes the share of what is
//! left that the time gone asks for, what is left measured anew. Scrolled by hand meanwhile, it stops where it is; with
//! motion reduced it is there at once.

use crate::review::Review;
use artoo_ui_kit::motion;
use gpui::{Context, ListOffset, ListState, Pixels, Point, Task, px};
use std::time::{Duration, Instant};

/// How long one takes, however far.
const TIME: Duration = Duration::from_millis(320);
const FRAME: Duration = Duration::from_millis(8);
/// Farther than this many views, it starts from there: what flies by faster is not seen.
const VIEWS: f32 = 4.;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Goal {
    /// List row at the top of the diff.
    Row(usize),
    /// The diff this much further.
    By(Pixels),
    /// The page viewed alone, scrolled so.
    Page(Pixels),
}

pub(crate) struct Glide {
    goal: Goal,
    began: Instant,
    /// The share of the way left at the last frame.
    left: f32,
    /// Where it put the view then: elsewhere now, someone scrolled.
    put: Option<Put>,
    _frames: Task<()>,
}

#[derive(Clone, Copy, PartialEq)]
enum Put {
    List(usize, Pixels),
    Page(Point<Pixels>),
}

impl Review {
    pub(crate) fn glide(&mut self, goal: Goal, cx: &mut Context<Self>) {
        let seen = match goal {
            Goal::Page(_) => true,
            _ => self.diff_list.viewport_bounds().size.height > px(0.),
        };
        if cx.reduce_motion() || !seen {
            self.glide = None;
            return self.glide_ends(goal);
        }
        if let Goal::Row(row) = goal {
            self.come_near(row);
        }
        let frames = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                match this.update(cx, |rv, cx| rv.glide_on(cx)) {
                    Ok(true) => {}
                    _ => return,
                }
            }
        });
        self.glide = Some(Glide {
            goal,
            began: Instant::now(),
            left: 1.,
            put: None,
            _frames: frames,
        });
        cx.notify();
    }

    /// A frame of it; whether more come.
    fn glide_on(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(glide) = &self.glide else {
            return false;
        };
        let (goal, was, put) = (glide.goal, glide.left, glide.put);
        if put.is_some_and(|put| put != self.view_at(goal)) {
            self.glide = None;
            return false;
        }
        let gone = glide.began.elapsed().as_secs_f32() / TIME.as_secs_f32();
        let left = 1. - motion::ease_curve(gone);
        if gone >= 1. || left < 0.002 {
            // `By` has no place of its own to end at: the rest of its way.
            match goal {
                Goal::By(by) => self.diff_list.scroll_by(by * was),
                goal => self.glide_ends(goal),
            }
            self.glide = None;
            cx.notify();
            return false;
        }
        let share = 1. - left / was;
        match goal {
            Goal::Row(row) => walk(&self.diff_list, row, share, px(self.row_height())),
            Goal::By(by) => self.diff_list.scroll_by(by * (was - left)),
            Goal::Page(y) => {
                let scroll = &self.page.scroll;
                let at = scroll.offset();
                scroll.set_offset(gpui::point(at.x, at.y + (y - at.y) * share));
            }
        }
        let put = self.view_at(goal);
        if let Some(glide) = &mut self.glide {
            (glide.left, glide.put) = (left, Some(put));
        }
        cx.notify();
        true
    }

    fn view_at(&self, goal: Goal) -> Put {
        match goal {
            Goal::Page(_) => Put::Page(self.page.scroll.offset()),
            _ => {
                let top = self.diff_list.logical_scroll_top();
                Put::List(top.item_ix, top.offset_in_item)
            }
        }
    }

    fn glide_ends(&self, goal: Goal) {
        match goal {
            Goal::Row(row) => self.diff_list.scroll_to(ListOffset {
                item_ix: row,
                offset_in_item: px(0.),
            }),
            Goal::By(by) => self.diff_list.scroll_by(by),
            Goal::Page(y) => {
                let scroll = &self.page.scroll;
                scroll.set_offset(gpui::point(scroll.offset().x, y));
            }
        }
    }

    /// Row `row` farther than `VIEWS` views away: the view that near to it.
    fn come_near(&self, row: usize) {
        let height = px(self.row_height());
        let most = (self.diff_list.viewport_bounds().size.height * VIEWS / height) as usize;
        let top = self.diff_list.logical_scroll_top().item_ix;
        let near = top.clamp(row.saturating_sub(most), row + most);
        if near != top {
            self.diff_list.scroll_to(ListOffset {
                item_ix: near,
                offset_in_item: px(0.),
            });
        }
    }
}

/// `list` scrolled `share` of its way to row `to`, a row not drawn yet taken as `line` tall.
fn walk(list: &ListState, to: usize, share: f32, line: Pixels) {
    let top = list.logical_scroll_top();
    let start = top.item_ix.min(to);
    // Rows over the view are measured from the first of them.
    if start < top.item_ix {
        list.scroll_to(ListOffset {
            item_ix: start,
            offset_in_item: px(0.),
        });
    }
    let heights: Vec<Pixels> = (start..top.item_ix.max(to) + 1)
        .map(|ix| list.bounds_for_item(ix).map_or(line, |b| b.size.height))
        .collect();
    let (ix, offset) = along(
        &heights,
        top.item_ix - start,
        top.offset_in_item,
        to - start,
        share,
    );
    list.scroll_to(ListOffset {
        item_ix: start + ix,
        offset_in_item: offset,
    });
}

/// Among rows `heights` tall, `offset` into row `at`: where `share` of the way to the top of row `to` is.
fn along(heights: &[Pixels], at: usize, offset: Pixels, to: usize, share: f32) -> (usize, Pixels) {
    let top = |ix: usize| heights[..ix].iter().fold(px(0.), |sum, &h| sum + h);
    let from = top(at) + offset;
    let mut y = from + (top(to) - from) * share;
    for (ix, &height) in heights.iter().enumerate() {
        if y < height {
            return (ix, y.max(px(0.)));
        }
        y -= height;
    }
    (to, px(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Render, div, prelude::*};

    #[test]
    fn a_glide_goes_by_the_rows_heights_down_and_up() {
        // Code rows of 20 and a comment of 200 between them.
        let rows = [20., 20., 200., 20., 20.].map(px);
        // From the top to the last row 260 down: half is 130, 90 into the comment.
        assert_eq!(along(&rows, 0, px(0.), 4, 0.5), (2, px(90.)));
        assert_eq!(along(&rows, 0, px(0.), 4, 1.), (4, px(0.)));
        // Back up from the middle of the last one.
        assert_eq!(along(&rows, 4, px(10.), 0, 0.), (4, px(10.)));
        assert_eq!(along(&rows, 4, px(10.), 0, 0.5), (2, px(95.)));
        assert_eq!(along(&rows, 4, px(10.), 0, 1.), (0, px(0.)));
    }

    /// 300 rows of 20, each tenth one 90 tall.
    struct Rows(ListState);

    impl Render for Rows {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let row = |ix: usize, _: &mut gpui::Window, _: &mut gpui::App| {
                let height = if ix % 10 == 5 { 90. } else { 20. };
                div().w_full().h(px(height)).into_any_element()
            };
            div()
                .size_full()
                .child(gpui::list(self.0.clone(), row).size_full())
        }
    }

    /// Frames of `rows`, `each` told of them, until the review's glide is over.
    fn frames(
        cx: &mut gpui::VisualTestContext,
        rows: &gpui::Entity<Rows>,
        rv: &gpui::Entity<Review>,
        mut each: impl FnMut(usize, &ListState),
    ) {
        let list = rv.read_with(cx, |rv, _| rv.diff_list.clone());
        for frame in 0..200 {
            rows.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            each(frame, &list);
            if rv.read_with(cx, |rv, _| rv.glide.is_none()) {
                return;
            }
            std::thread::sleep(FRAME);
            cx.executor().advance_clock(FRAME);
            cx.run_until_parked();
        }
        panic!("it never came to an end");
    }

    #[gpui::test]
    fn a_change_is_scrolled_to_down_and_up_and_a_hand_on_the_wheel_stops_it(
        cx: &mut gpui::TestAppContext,
    ) {
        let rv = cx.new(|_| Review::new(artoo_core::storage::Settings::default()));
        rv.update(cx, |rv, _| rv.diff_list.reset(300));
        let list = rv.read_with(cx, |rv, _| rv.diff_list.clone());
        let (rows, cx) = cx.add_window_view(|_, _| Rows(list));
        let top = |list: &ListState| list.logical_scroll_top().item_ix;
        for (from, to) in [(0, 60), (60, 20)] {
            let mut seen = Vec::new();
            frames(cx, &rows, &rv, |frame, list| {
                if frame == 0 {
                    assert_eq!(top(list), from);
                }
            });
            rv.update(cx, |rv, cx| rv.glide(Goal::Row(to), cx));
            frames(cx, &rows, &rv, |_, list| seen.push(top(list)));
            assert!(seen.len() > 5, "{seen:?}");
            let on = |w: &[usize]| {
                if to > from {
                    w[0] <= w[1]
                } else {
                    w[0] >= w[1]
                }
            };
            assert!(seen.windows(2).all(on), "{seen:?}");
            let end = rv.read_with(cx, |rv, _| rv.diff_list.logical_scroll_top());
            assert_eq!((end.item_ix, end.offset_in_item), (to, px(0.)));
        }
        // Scrolled by hand on its way: it stays where the hand put it.
        rv.update(cx, |rv, cx| rv.glide(Goal::Row(100), cx));
        frames(cx, &rows, &rv, |frame, list| {
            if frame == 4 {
                list.scroll_by(px(-40.));
            }
        });
        let end = rv.read_with(cx, |rv, _| rv.diff_list.logical_scroll_top().item_ix);
        assert!(end < 100, "{end}");
    }
}
