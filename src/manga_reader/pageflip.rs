//! Single/double spread PageFlip surface with zoom, pan, and edge click/drag gestures.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::motion::{drag_release_spring, drag_release_spring_with_velocity, is_reduced_motion};
use bento::shell::is_mobile_platform;
use bento::ui::{icons, radius};
use nsh_core::Haptic;
use nsh_core::prelude::*;

use crate::hud::{reader_color, reader_svg_icon};
use crate::i18n::tr;
use crate::models::{FitMode, PrioritizeVisibleCallback};

use super::MangaReaderHost;

/// Visual swipe direction helper: dragging left (`delta < 0.0`) pulls the visual-right page
/// into view (`next_page`), while dragging right (`delta > 0.0`) pulls the visual-left page
/// into view (`prev_page`). Hosts handle RTL logical inversion inside `prev_page` / `next_page`.
pub(super) fn swipe_triggers_visual_right(delta: f32) -> bool {
    delta < 0.0
}

fn page_fallback_placeholder() -> impl IntoElement {
    view()
        .absolute()
        .inset_0()
        .items_center()
        .justify_center()
        .child(
            view()
                .w(px(320.0))
                .h(px(420.0))
                .rounded(radius)
                .border_1()
                .border_color(move || reader_color("reader-overlay-border"))
                .bg(move || reader_color("reader-overlay"))
                .items_center()
                .justify_center()
                .child(reader_svg_icon(icons::IMAGE, 28.0, move || {
                    reader_color("reader-overlay-muted")
                })),
        )
}

fn single_page_view(
    host: MangaReaderHost,
    viewport: Signal<(f32, f32)>,
    index_fn: impl Fn() -> usize + Clone + 'static,
) -> impl IntoElement {
    let h_loaded = host.clone();
    let h_img = host.clone();
    let h_fit1 = host.clone();
    let h_fit2 = host.clone();
    let h_fit3 = host;
    let idx_loaded = index_fn.clone();
    view()
        .w_full()
        .h_full()
        .relative()
        .items_center()
        .justify_center()
        .child(
            image(move || h_img.page_image_src_or_request(index_fn()))
                .object_fit(move || match (h_fit1.fit_mode)() {
                    FitMode::Actual => ResizeMode::Center,
                    _ => ResizeMode::Contain,
                })
                .w(move || match (h_fit2.fit_mode)() {
                    FitMode::Width | FitMode::Best => px(viewport.get().0.max(160.0)).into(),
                    FitMode::Height | FitMode::Actual => Length::Auto,
                })
                .h(move || match (h_fit3.fit_mode)() {
                    FitMode::Height | FitMode::Best => px(viewport.get().1.max(160.0)).into(),
                    FitMode::Width | FitMode::Actual => Length::Auto,
                }),
        )
        .child(when(
            move || (h_loaded.image_src)(idx_loaded()).is_none(),
            page_fallback_placeholder,
        ))
}

fn spread_slot_view(
    host: MangaReaderHost,
    image_count: Memo<usize>,
    viewport: Signal<(f32, f32)>,
    index_fn: impl Fn() -> usize + Clone + 'static,
) -> impl IntoElement {
    let idx_chk = index_fn.clone();
    view()
        .flex_1()
        .h_full()
        .items_center()
        .justify_center()
        .child(when(
            move || idx_chk() < image_count.get(),
            move || {
                let h_loaded = host.clone();
                let h_img = host.clone();
                let h_fit1 = host.clone();
                let h_fit2 = host.clone();
                let h_fit3 = host.clone();
                let idx_loaded = index_fn.clone();
                let idx_img = index_fn.clone();
                view()
                    .w_full()
                    .h_full()
                    .relative()
                    .items_center()
                    .justify_center()
                    .child(
                        image(move || h_img.page_image_src_or_request(idx_img()))
                            .object_fit(move || match (h_fit1.fit_mode)() {
                                FitMode::Actual => ResizeMode::Center,
                                _ => ResizeMode::Contain,
                            })
                            .w(move || match (h_fit2.fit_mode)() {
                                FitMode::Width | FitMode::Best => {
                                    px(((viewport.get().0 - 24.0) * 0.5).max(120.0)).into()
                                }
                                FitMode::Height | FitMode::Actual => Length::Auto,
                            })
                            .h(move || match (h_fit3.fit_mode)() {
                                FitMode::Height | FitMode::Best => {
                                    px((viewport.get().1 - 16.0).max(120.0)).into()
                                }
                                FitMode::Width | FitMode::Actual => Length::Auto,
                            }),
                    )
                    .child(when(
                        move || (h_loaded.image_src)(idx_loaded()).is_none(),
                        page_fallback_placeholder,
                    ))
            },
        ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn pageflip_reader_view(
    host: MangaReaderHost,
    images_memo: Memo<Vec<String>>,
    image_count: Memo<usize>,
    viewport: Signal<(f32, f32)>,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
    prefetch_paused: Memo<bool>,
    prioritize_visible: Option<PrioritizeVisibleCallback>,
) -> impl IntoElement {
    let h_pf_req = host.clone();
    effect(move || {
        let _ = (h_pf_req.chapter_index)();
        let cur = (h_pf_req.page)();
        let is_double = h_pf_req.is_double();
        let paused = prefetch_paused.get();
        images_memo.with(|imgs| {
            if imgs.is_empty() {
                return;
            }
            let first = cur.min(imgs.len() - 1);
            let last = if is_double {
                (first + 1).min(imgs.len() - 1)
            } else {
                first
            };
            if let Some(prio) = &prioritize_visible {
                let visible: Vec<usize> = (first..=last).collect();
                prio(&visible);
            }
            for path in imgs.iter().take(last + 1).skip(first) {
                (h_pf_req.request_image)(path);
            }
            if !paused {
                let next_end = (last + 2).min(imgs.len() - 1);
                for path in imgs.iter().take(next_end + 1).skip(last + 1) {
                    (h_pf_req.request_image)(path);
                }
                if first > 0 {
                    (h_pf_req.request_image)(&imgs[first - 1]);
                }
            }
        });
    });

    let drag_last: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let swipe_start: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let swipe_last: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let drag_moved: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let last_swipe_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let swipe_drag_x = animated_value(0.0_f32);
    let swipe_drag_x_move = swipe_drag_x;
    let swipe_drag_x_end = swipe_drag_x;
    let swipe_drag_x_term = swipe_drag_x;
    let swipe_drag_x_eff = swipe_drag_x;
    let h_touch_move = host.clone();

    effect(move || {
        if is_reduced_motion() {
            swipe_drag_x_eff.set(0.0);
        }
    });

    let dl_down = Rc::clone(&drag_last);
    let ss_down = Rc::clone(&swipe_start);
    let sl_down = Rc::clone(&swipe_last);
    let dm_down = Rc::clone(&drag_moved);
    let dl_move = Rc::clone(&drag_last);
    let ss_move = Rc::clone(&swipe_start);
    let sl_move = Rc::clone(&swipe_last);
    let dm_move = Rc::clone(&drag_moved);
    let dl_up = Rc::clone(&drag_last);
    let ss_up = Rc::clone(&swipe_start);
    let sl_up = Rc::clone(&swipe_last);
    let dm_up = Rc::clone(&drag_moved);
    let dl_press_up = Rc::clone(&drag_last);
    let ss_press_up = Rc::clone(&swipe_start);
    let sl_press_up = Rc::clone(&swipe_last);
    let dm_press_up = Rc::clone(&drag_moved);

    let dm_left = Rc::clone(&drag_moved);
    let dm_center = Rc::clone(&drag_moved);
    let dm_right = Rc::clone(&drag_moved);

    let dl_touch_grant = Rc::clone(&drag_last);
    let ss_touch_grant = Rc::clone(&swipe_start);
    let sl_touch_grant = Rc::clone(&swipe_last);
    let dm_touch_grant = Rc::clone(&drag_moved);
    let dl_touch_move = Rc::clone(&drag_last);
    let dm_touch_move = Rc::clone(&drag_moved);
    let dl_touch_end = Rc::clone(&drag_last);
    let ss_touch_end = Rc::clone(&swipe_start);
    let sl_touch_end = Rc::clone(&swipe_last);
    let dm_touch_end = Rc::clone(&drag_moved);
    let st_touch_end = Rc::clone(&last_swipe_turn);
    let dl_touch_term = Rc::clone(&drag_last);
    let ss_touch_term = Rc::clone(&swipe_start);
    let sl_touch_term = Rc::clone(&swipe_last);
    let dm_touch_term = Rc::clone(&drag_moved);
    let h_touch_end = host.clone();

    let h_dbl = host.clone();
    let h_spread = host.clone();
    let h_single = host.clone();
    let h_swipe_up = host.clone();
    let h_swipe_press_up = host.clone();
    let h_prev_label = host.clone();
    let h_prev = host.clone();
    let h_hud = host.clone();
    let h_next_label = host.clone();
    let h_next = host;

    view()
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .claim_touches(
            TouchClaim::on_move()
                .capture()
                .ask(move |req: &ClaimRequest| {
                    let dx = req.event.gesture.delta.x.0.abs();
                    let dy = req.event.gesture.delta.y.0.abs();
                    if zoom.get_untracked() > 1.0 {
                        if dx > 6.0 || dy > 6.0 {
                            req.claim();
                        }
                    } else if dx > 10.0 && dx > dy * 1.1 {
                        req.claim();
                    }
                }),
        )
        .keep_touches(true)
        .on_responder_grant(move |e: &ResponderEvent| {
            dm_touch_grant.set(true);
            ss_touch_grant.set(None);
            sl_touch_grant.set(None);
            dl_touch_grant.set(Some((e.page.x.0, e.page.y.0)));
        })
        .on_responder_move(move |e: &ResponderEvent| {
            dm_touch_move.set(true);
            if zoom.get_untracked() > 1.0 {
                let x = e.page.x.0;
                let y = e.page.y.0;
                if let Some((lx, ly)) = dl_touch_move.get() {
                    let dx = x - lx;
                    let dy = y - ly;
                    if dx.abs() > 0.0 || dy.abs() > 0.0 {
                        dl_touch_move.set(Some((x, y)));
                        let (px0, py0) = pan.get_untracked();
                        pan.set((px0 + dx, py0 + dy));
                    }
                } else {
                    dl_touch_move.set(Some((x, y)));
                }
            } else if !is_reduced_motion() {
                let raw_dx = e.gesture.delta.x.0;
                let cur = untracked(|| (h_touch_move.page)());
                let total = image_count.get_untracked();
                let rtl = untracked(|| (h_touch_move.rtl)());
                let at_start = cur == 0 && !untracked(|| (h_touch_move.has_prev_chapter)());
                let step = if untracked(|| h_touch_move.is_double()) {
                    2
                } else {
                    1
                };
                let at_end =
                    (cur + step >= total) && !untracked(|| (h_touch_move.has_next_chapter)());
                let pushing_edge = if rtl {
                    (raw_dx < 0.0 && at_start) || (raw_dx > 0.0 && at_end)
                } else {
                    (raw_dx > 0.0 && at_start) || (raw_dx < 0.0 && at_end)
                };
                let damped = if pushing_edge {
                    (raw_dx * 0.28).clamp(-64.0, 64.0)
                } else {
                    raw_dx.clamp(-180.0, 180.0)
                };
                swipe_drag_x_move.set(damped);
            }
        })
        .on_responder_release(move |e: &ResponderEvent| {
            dl_touch_end.set(None);
            ss_touch_end.set(None);
            sl_touch_end.set(None);
            dm_touch_end.set(true);
            let vx = e.gesture.vx;
            if is_reduced_motion() {
                swipe_drag_x_end.set(0.0);
            } else {
                swipe_drag_x_end.spring(0.0, drag_release_spring_with_velocity(vx));
            }
            if zoom.get_untracked() <= 1.0 {
                let dx = e.gesture.delta.x.0;
                let dy = e.gesture.delta.y.0;
                if (dx.abs() >= 36.0 || vx.abs() >= 350.0) && dx.abs() > dy.abs() * 1.1 {
                    let now = Instant::now();
                    let allow = st_touch_end
                        .get()
                        .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(180));
                    if allow {
                        st_touch_end.set(Some(now));
                        let delta = if dx.abs() >= 36.0 { dx } else { vx };
                        let go_visual_right = swipe_triggers_visual_right(delta);
                        if is_mobile_platform() {
                            bento::motion::trigger_haptic(Haptic::Selection);
                        }
                        let h_defer = h_touch_end.clone();
                        // Defer page/chapter switch out of on_responder_release so the
                        // touch responder finishes releasing cleanly before loading unmounts this view.
                        spawn(async move {
                            if go_visual_right {
                                (h_defer.next_page)();
                            } else {
                                (h_defer.prev_page)();
                            }
                        });
                    }
                }
            }
        })
        .on_responder_terminate(move |_: &ResponderEvent| {
            dl_touch_term.set(None);
            ss_touch_term.set(None);
            sl_touch_term.set(None);
            dm_touch_term.set(false);
            if is_reduced_motion() {
                swipe_drag_x_term.set(0.0);
            } else {
                swipe_drag_x_term.spring(0.0, drag_release_spring());
            }
        })
        .on_press_down(move |e: &PressEvent| {
            let pos = (e.page_position.x.0, e.page_position.y.0);
            dm_down.set(false);
            if zoom.get_untracked() > 1.0 {
                dl_down.set(Some(pos));
                ss_down.set(None);
                sl_down.set(None);
            } else {
                dl_down.set(None);
                ss_down.set(Some(pos));
                sl_down.set(Some(pos));
            }
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if e.pressed_button == Some(MouseButton::Left) {
                let x = e.page_position.x.0;
                let y = e.page_position.y.0;
                if zoom.get_untracked() > 1.0 {
                    if let Some((lx, ly)) = dl_move.get() {
                        let dx = x - lx;
                        let dy = y - ly;
                        if dx.abs() > 2.0 || dy.abs() > 2.0 {
                            dm_move.set(true);
                        }
                        if dx.abs() > 0.0 || dy.abs() > 0.0 {
                            dl_move.set(Some((x, y)));
                            let (px0, py0) = pan.get_untracked();
                            pan.set((px0 + dx, py0 + dy));
                        }
                    } else {
                        dl_move.set(Some((x, y)));
                    }
                } else if let Some((sx, sy)) = ss_move.get() {
                    sl_move.set(Some((x, y)));
                    if (x - sx).abs() > 8.0 || (y - sy).abs() > 8.0 {
                        dm_move.set(true);
                    }
                }
            }
        })
        .on_mouse_up(move |_: &MouseEvent| {
            dl_up.set(None);
            if let (Some((sx, sy)), Some((ex, ey))) = (ss_up.take(), sl_up.take()) {
                let dx = ex - sx;
                let dy = ey - sy;
                if dx.abs() >= 48.0 && dx.abs() > dy.abs() * 1.2 {
                    dm_up.set(true);
                    if swipe_triggers_visual_right(dx) {
                        (h_swipe_up.next_page)();
                    } else {
                        (h_swipe_up.prev_page)();
                    }
                }
            }
        })
        .on_press_up(move || {
            dl_press_up.set(None);
            if let (Some((sx, sy)), Some((ex, ey))) = (ss_press_up.take(), sl_press_up.take()) {
                let dx = ex - sx;
                let dy = ey - sy;
                if dx.abs() >= 48.0 && dx.abs() > dy.abs() * 1.2 {
                    dm_press_up.set(true);
                    if swipe_triggers_visual_right(dx) {
                        (h_swipe_press_up.next_page)();
                    } else {
                        (h_swipe_press_up.prev_page)();
                    }
                }
            }
        })
        .child(
            view()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .scale(move || zoom.get())
                .translate_x(move || px(pan.get().0))
                .translate_y(move || px(pan.get().1))
                .child(
                    view()
                        .w_full()
                        .h_full()
                        .items_center()
                        .justify_center()
                        .bind_translate_x(&swipe_drag_x)
                        .child(
                            when(
                                move || h_dbl.is_double(),
                                move || {
                                    let h_l = h_spread.clone();
                                    let h_r = h_spread.clone();
                                    let left_idx = move || {
                                        let p = (h_l.page)();
                                        if (h_l.rtl)() { p + 1 } else { p }
                                    };
                                    let right_idx = move || {
                                        let p = (h_r.page)();
                                        if (h_r.rtl)() { p } else { p + 1 }
                                    };
                                    view()
                                        .w_full()
                                        .h_full()
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap_2()
                                        .px_2()
                                        .child(spread_slot_view(
                                            h_spread.clone(),
                                            image_count,
                                            viewport,
                                            left_idx,
                                        ))
                                        .child(spread_slot_view(
                                            h_spread.clone(),
                                            image_count,
                                            viewport,
                                            right_idx,
                                        ))
                                },
                            )
                            .otherwise(move || {
                                let h_p = h_single.clone();
                                view()
                                    .w_full()
                                    .h_full()
                                    .items_center()
                                    .justify_center()
                                    .child(single_page_view(
                                        h_single.clone(),
                                        viewport,
                                        move || (h_p.page)(),
                                    ))
                            }),
                        ),
                ),
        )
        .child(
            view()
                .absolute()
                .inset_0()
                .flex_row()
                .child(
                    view()
                        .w(relative(0.25))
                        .h_full()
                        .role(AccessibilityRole::Button)
                        .label(move || {
                            if (h_prev_label.rtl)() {
                                tr("ReaderTapNext")
                            } else {
                                tr("ReaderTapPrev")
                            }
                        })
                        .on_press(move || {
                            if !dm_left.replace(false) {
                                let h = h_prev.clone();
                                spawn(async move { (h.prev_page)() });
                            }
                        }),
                )
                .child(
                    view()
                        .test_id("reader-tap-toggle-hud")
                        .w(relative(0.50))
                        .h_full()
                        .role(AccessibilityRole::Button)
                        .label(move || tr("ReaderToggleHud"))
                        .on_press(move || {
                            if !dm_center.replace(false) {
                                (h_hud.toggle_hud)();
                            }
                        }),
                )
                .child(
                    view()
                        .w(relative(0.25))
                        .h_full()
                        .role(AccessibilityRole::Button)
                        .label(move || {
                            if (h_next_label.rtl)() {
                                tr("ReaderTapPrev")
                            } else {
                                tr("ReaderTapNext")
                            }
                        })
                        .on_press(move || {
                            if !dm_right.replace(false) {
                                let h = h_next.clone();
                                spawn(async move { (h.next_page)() });
                            }
                        }),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::swipe_triggers_visual_right;

    #[test]
    fn swipe_direction_maps_to_visual_neighbors() {
        // Dragging left (negative dx) pulls the visual-right page (`next_page`);
        // dragging right (positive dx) pulls the visual-left page (`prev_page`).
        // Hosts perform RTL logical inversion inside `prev_page` / `next_page`.
        assert!(swipe_triggers_visual_right(-60.0));
        assert!(!swipe_triggers_visual_right(60.0));
    }
}
