//! Scrollable and compositor-animated paginated surfaces for [super::novel_reader_screen].

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::motion::{drag_release_spring, drag_release_spring_with_velocity, is_reduced_motion};
use bento::shell::is_mobile_platform;
use bento::ui::{icons, radius};
use nsh_base::button;
use nsh_core::Haptic;
use nsh_core::LineHeight;
use nsh_core::prelude::*;

use crate::hud::{reader_focus_ring, reader_svg_icon};
use crate::i18n::tr;
use crate::novel::{NovelBlock, NovelColumns, NovelPageMode, NovelPageSlice};

use super::{NovelReaderHost, SpreadSnapshot, reader_safe_insets};

#[allow(clippy::too_many_arguments)]
pub(super) fn novel_scroll_surface(
    host: NovelReaderHost,
    blocks: Memo<Vec<NovelBlock>>,
    pages: Memo<Vec<NovelPageSlice>>,
    page_idx: Signal<usize>,
    lightbox_src: Signal<Option<String>>,
    scroll_ref: ElementRef,
    scroll_viewport_h: Stored<f32>,
    scroll_content_h: Stored<f32>,
    pending_scroll_restore: Rc<Cell<bool>>,
    suppress_scroll_until: Rc<Cell<Option<Instant>>>,
) -> impl IntoElement {
    let h_hud = host.clone();
    let h_hud_top = host.clone();
    let h_hud_bot = host.clone();
    let h_hud_empty = host.clone();
    let h_empty = host.clone();
    let h_vpad_top = host.clone();
    let h_vpad_bot = host.clone();
    let h_pad = host.clone();
    let h_gap = host.clone();
    let h_scroll = host.clone();
    let h_dyn = host;

    let try_restore_scroll = {
        let pending = Rc::clone(&pending_scroll_restore);
        let suppress = Rc::clone(&suppress_scroll_until);
        move || {
            if !pending.get() {
                return;
            }
            let max_scroll = (scroll_content_h.get() - scroll_viewport_h.get()).max(0.0);
            if max_scroll <= 1.0 {
                return;
            }
            let total = pages.with_untracked(Vec::len);
            if total <= 1 {
                pending.set(false);
                return;
            }
            let target = page_idx.get_untracked().min(total - 1);
            let ratio = (target as f32 / (total - 1) as f32).clamp(0.0, 1.0);
            pending.set(false);
            suppress.set(Some(Instant::now() + Duration::from_millis(80)));
            scroll_ref.scroll_to(point(px(0.0), px(ratio * max_scroll)), false);
        }
    };
    let restore_on_vp = try_restore_scroll.clone();
    let restore_on_content = try_restore_scroll;
    let suppress_on_scroll = Rc::clone(&suppress_scroll_until);

    list(
        move || blocks.with(Vec::len),
        move |pos| {
            let h_pad = h_pad.clone();
            let h_gap = h_gap.clone();
            let h_hud = h_hud.clone();
            let h_dyn = h_dyn.clone();
            view()
                .w_full()
                .px(move || px((h_pad.settings)().padding as f32))
                .pb(move || px((h_gap.settings)().paragraph_spacing as f32))
                .on_press(move || (h_hud.toggle_hud)())
                .child(dynamic(move || {
                    let Some(block) = blocks.with(|items| items.get(pos.index()).cloned()) else {
                        return view().into_element();
                    };
                    render_novel_block(h_dyn.clone(), block, true, lightbox_src).into_element()
                }))
        },
    )
    .key_at(move |i| {
        blocks.with(|items| {
            items
                .get(i)
                .map(|b| match b {
                    NovelBlock::Heading { char_offset, .. } => (0u8, *char_offset, i),
                    NovelBlock::Paragraph { char_offset, .. } => (1u8, *char_offset, i),
                    NovelBlock::Illustration { char_offset, .. } => (2u8, *char_offset, i),
                })
                .unwrap_or((3u8, 0, i))
        })
    })
    .element_ref(&scroll_ref)
    .flex_1()
    .h_full()
    .on_layout(move |b: &Bounds<Points>| {
        scroll_viewport_h.replace(b.size.height.0);
        restore_on_vp();
    })
    .on_scroll(move |e: &ScrollEvent| {
        scroll_viewport_h.replace(e.size.height.0);
        scroll_content_h.replace(e.content_size.height.0);
        restore_on_content();
        if suppress_on_scroll
            .get()
            .is_some_and(|until| Instant::now() < until)
        {
            return;
        }
        let max_scroll = (e.content_size.height.0 - e.size.height.0).max(0.0);
        if max_scroll <= 1.0 {
            return;
        }
        let ratio = (e.offset.y.0 / max_scroll).clamp(0.0, 1.0);
        pages.with_untracked(|list| {
            if !list.is_empty() {
                let target = ((ratio * list.len().saturating_sub(1) as f32).round() as usize)
                    .min(list.len() - 1);
                if page_idx.get_untracked() != target {
                    page_idx.set(target);
                    if let Some(slice) = list.get(target) {
                        (h_scroll.set_char_offset)(slice.start_char_offset);
                    }
                }
            }
        });
    })
    .header(
        view()
            .w_full()
            .h(move || {
                px(reader_safe_insets().top + (h_vpad_top.settings)().vertical_padding as f32)
            })
            .on_press(move || (h_hud_top.toggle_hud)()),
    )
    .footer(
        view()
            .w_full()
            .h(move || {
                let insets = reader_safe_insets();
                let base = (h_vpad_bot.settings)().vertical_padding as f32;
                let reserve = if (h_vpad_bot.show_status_bar)() {
                    if bento::shell::is_mobile_platform() {
                        30.0
                    } else {
                        28.0
                    }
                } else {
                    8.0
                };
                px(insets.bottom + base + reserve)
            })
            .on_press(move || (h_hud_bot.toggle_hud)()),
    )
    .empty(
        view()
            .w_full()
            .py_12()
            .items_center()
            .on_press(move || (h_hud_empty.toggle_hud)())
            .child(
                text(move || tr("NovelEmptyChapter"))
                    .text_sm()
                    .text_color(move || h_empty.muted()),
            ),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn novel_paginated_surface(
    host: NovelReaderHost,
    pages: Memo<Vec<NovelPageSlice>>,
    chapter_count: Memo<usize>,
    page_idx: Signal<usize>,
    columns: Memo<NovelColumns>,
    prev_under_snap: Signal<Option<SpreadSnapshot>>,
    prev_over_snap: Signal<Option<SpreadSnapshot>>,
    curr_x: AnimatedValue,
    curr_opacity: AnimatedValue,
    prev_x: AnimatedValue,
    prev_opacity: AnimatedValue,
    cover_out_x: AnimatedValue,
    cover_out_opacity: AnimatedValue,
    lightbox_src: Signal<Option<String>>,
    flip_prev: impl Fn(i32) + Clone + 'static,
    flip_next: impl Fn(i32) + Clone + 'static,
) -> impl IntoElement {
    let swipe_start: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let swipe_last: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let drag_moved: Rc<Cell<bool>> = Rc::new(Cell::new(false));

    let ss_down = Rc::clone(&swipe_start);
    let sl_down = Rc::clone(&swipe_last);
    let dm_down = Rc::clone(&drag_moved);
    let ss_move = Rc::clone(&swipe_start);
    let sl_move = Rc::clone(&swipe_last);
    let dm_move = Rc::clone(&drag_moved);
    let ss_up = Rc::clone(&swipe_start);
    let sl_up = Rc::clone(&swipe_last);
    let dm_up = Rc::clone(&drag_moved);
    let ss_press_up = Rc::clone(&swipe_start);
    let sl_press_up = Rc::clone(&swipe_last);
    let dm_press_up = Rc::clone(&drag_moved);

    let dm_left = Rc::clone(&drag_moved);
    let dm_center = Rc::clone(&drag_moved);
    let dm_right = Rc::clone(&drag_moved);

    let dm_touch_grant = Rc::clone(&drag_moved);
    let dm_touch_end = Rc::clone(&drag_moved);
    let dm_touch_term = Rc::clone(&drag_moved);
    let ss_touch_end = Rc::clone(&swipe_start);
    let sl_touch_end = Rc::clone(&swipe_last);
    let ss_touch_term = Rc::clone(&swipe_start);
    let sl_touch_term = Rc::clone(&swipe_last);
    let last_swipe_turn: Rc<Cell<Option<std::time::Instant>>> = Rc::new(Cell::new(None));
    let st_touch_end = Rc::clone(&last_swipe_turn);
    let fp_touch_end = flip_prev.clone();
    let fn_touch_end = flip_next.clone();

    let fp_swipe_up = flip_prev.clone();
    let fn_swipe_up = flip_next.clone();
    let fp_swipe_press_up = flip_prev.clone();
    let fn_swipe_press_up = flip_next.clone();
    let fp_left = flip_prev;
    let fn_right = flip_next;
    let h_bg1 = host.clone();
    let h_l1 = host.clone();
    let h_bg2 = host.clone();
    let h_l2 = host.clone();
    let h_bg3 = host.clone();
    let h_l3 = host.clone();
    let h_touch_move = host.clone();
    let curr_x_move = curr_x;
    let curr_x_release = curr_x;
    let curr_x_term = curr_x;
    let h_hud = host;

    view()
        .flex_1()
        .h_full()
        .relative()
        .overflow_hidden()
        .claim_touches(
            TouchClaim::on_move()
                .capture()
                .ask(move |req: &ClaimRequest| {
                    let dx = req.event.gesture.delta.x.0.abs();
                    let dy = req.event.gesture.delta.y.0.abs();
                    if dx > 10.0 && dx > dy * 1.1 {
                        req.claim();
                    }
                }),
        )
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            dm_touch_grant.set(true);
        })
        .on_responder_move(move |e: &ResponderEvent| {
            if is_reduced_motion() {
                return;
            }
            let mode = untracked(|| (h_touch_move.settings)().page_mode);
            if mode == NovelPageMode::Slide || mode == NovelPageMode::Cover {
                let raw_dx = e.gesture.delta.x.0;
                let total = pages.with_untracked(Vec::len);
                let cur = page_idx.get_untracked();
                let ch_idx = untracked(|| (h_touch_move.chapter_index)());
                let ch_count = chapter_count.get_untracked();
                let at_start = cur == 0 && ch_idx == 0;
                let step = if columns.get_untracked() == NovelColumns::Double {
                    2
                } else {
                    1
                };
                let at_end = cur + step >= total && ch_idx + 1 >= ch_count;
                let damped = if (raw_dx > 0.0 && at_start) || (raw_dx < 0.0 && at_end) {
                    (raw_dx * 0.25).clamp(-60.0, 60.0)
                } else {
                    raw_dx.clamp(-180.0, 180.0)
                };
                curr_x_move.set(damped);
            }
        })
        .on_responder_release(move |e: &ResponderEvent| {
            ss_touch_end.set(None);
            sl_touch_end.set(None);
            dm_touch_end.set(true);
            let dx = e.gesture.delta.x.0;
            let dy = e.gesture.delta.y.0;
            let vx = e.gesture.vx;
            let turned = (dx.abs() >= 36.0 || vx.abs() >= 350.0) && dx.abs() > dy.abs() * 1.1;
            if turned {
                let now = std::time::Instant::now();
                let allow = st_touch_end.get().is_none_or(|prev| {
                    now.duration_since(prev) >= std::time::Duration::from_millis(180)
                });
                if allow {
                    st_touch_end.set(Some(now));
                    let go_next = if dx.abs() >= 36.0 { dx < 0.0 } else { vx < 0.0 };
                    if is_mobile_platform() {
                        bento::motion::trigger_haptic(Haptic::Selection);
                    }
                    let fn_defer = fn_touch_end.clone();
                    let fp_defer = fp_touch_end.clone();
                    spawn(async move {
                        if go_next {
                            fn_defer(1);
                        } else {
                            fp_defer(-1);
                        }
                    });
                    return;
                }
            }
            if is_reduced_motion() {
                curr_x_release.set(0.0);
            } else {
                curr_x_release.spring(0.0, drag_release_spring_with_velocity(vx));
            }
        })
        .on_responder_terminate(move |_: &ResponderEvent| {
            ss_touch_term.set(None);
            sl_touch_term.set(None);
            dm_touch_term.set(false);
            if is_reduced_motion() {
                curr_x_term.set(0.0);
            } else {
                curr_x_term.spring(0.0, drag_release_spring());
            }
        })
        .on_press_down(move |e: &PressEvent| {
            let pos = (e.page_position.x.0, e.page_position.y.0);
            dm_down.set(false);
            ss_down.set(Some(pos));
            sl_down.set(Some(pos));
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if e.pressed_button == Some(MouseButton::Left)
                && let Some((sx, sy)) = ss_move.get()
            {
                let x = e.page_position.x.0;
                let y = e.page_position.y.0;
                sl_move.set(Some((x, y)));
                if (x - sx).abs() > 8.0 || (y - sy).abs() > 8.0 {
                    dm_move.set(true);
                }
            }
        })
        .on_mouse_up(move |_: &MouseEvent| {
            if let (Some((sx, sy)), Some((ex, ey))) = (ss_up.take(), sl_up.take()) {
                let dx = ex - sx;
                let dy = ey - sy;
                if dx.abs() >= 48.0 && dx.abs() > dy.abs() * 1.2 {
                    dm_up.set(true);
                    if dx < 0.0 {
                        fn_swipe_up(1);
                    } else {
                        fp_swipe_up(-1);
                    }
                }
            }
        })
        .on_press_up(move || {
            if let (Some((sx, sy)), Some((ex, ey))) = (ss_press_up.take(), sl_press_up.take()) {
                let dx = ex - sx;
                let dy = ey - sy;
                if dx.abs() >= 48.0 && dx.abs() > dy.abs() * 1.2 {
                    dm_press_up.set(true);
                    if dx < 0.0 {
                        fn_swipe_press_up(1);
                    } else {
                        fp_swipe_press_up(-1);
                    }
                }
            }
        })
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(move || h_bg1.bg())
                .bind_translate_x(&prev_x)
                .bind_opacity(&prev_opacity)
                .child(dynamic(move || {
                    let Some(snap) = prev_under_snap.get() else {
                        return view().into_element();
                    };
                    let cols = if snap.right.is_some() {
                        NovelColumns::Double
                    } else {
                        NovelColumns::Single
                    };
                    render_spread_sheet(
                        h_l1.clone(),
                        Some(snap.left),
                        snap.right,
                        cols,
                        lightbox_src,
                    )
                    .into_element()
                })),
        )
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(move || h_bg2.bg())
                .bind_translate_x(&curr_x)
                .bind_opacity(&curr_opacity)
                .child(dynamic(move || {
                    let list = pages.get();
                    let idx = page_idx.get();
                    let cols = columns.get();
                    let left = list.get(idx).cloned();
                    let right = if cols == NovelColumns::Double {
                        list.get(idx + 1).cloned()
                    } else {
                        None
                    };
                    render_spread_sheet(h_l2.clone(), left, right, cols, lightbox_src)
                })),
        )
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(move || h_bg3.bg())
                .shadow_lg()
                .bind_translate_x(&cover_out_x)
                .bind_opacity(&cover_out_opacity)
                .child(dynamic(move || {
                    let Some(snap) = prev_over_snap.get() else {
                        return view().into_element();
                    };
                    let cols = if snap.right.is_some() {
                        NovelColumns::Double
                    } else {
                        NovelColumns::Single
                    };
                    render_spread_sheet(
                        h_l3.clone(),
                        Some(snap.left),
                        snap.right,
                        cols,
                        lightbox_src,
                    )
                    .into_element()
                })),
        )
        .child(
            view()
                .absolute()
                .top(px(52.0))
                .bottom(px(48.0))
                .left_0()
                .right_0()
                .flex_row()
                .child(
                    view()
                        .w(relative(0.22))
                        .h_full()
                        .role(AccessibilityRole::Button)
                        .label(move || tr("ReaderTapPrev"))
                        .on_press(move || {
                            if !dm_left.replace(false) {
                                fp_left(-1);
                            }
                        }),
                )
                .child(
                    view()
                        .flex_1()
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
                        .w(relative(0.22))
                        .h_full()
                        .role(AccessibilityRole::Button)
                        .label(move || tr("ReaderTapNext"))
                        .on_press(move || {
                            if !dm_right.replace(false) {
                                fn_right(1);
                            }
                        }),
                ),
        )
}

fn render_spread_sheet(
    host: NovelReaderHost,
    left: Option<NovelPageSlice>,
    right: Option<NovelPageSlice>,
    columns: NovelColumns,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    let h_pad_l = host.clone();
    let h_pad_r = host.clone();
    let h_vpad_top = host.clone();
    let h_vpad_bot = host.clone();

    view()
        .flex_1()
        .h_full()
        .pt(move || px(reader_safe_insets().top + (h_vpad_top.settings)().vertical_padding as f32))
        .pb(move || {
            let insets = reader_safe_insets();
            let base = (h_vpad_bot.settings)().vertical_padding as f32;
            let reserve = if (h_vpad_bot.show_status_bar)() {
                if bento::shell::is_mobile_platform() {
                    30.0
                } else {
                    24.0
                }
            } else {
                4.0
            };
            px(insets.bottom + base + reserve)
        })
        .pl(move || px(reader_safe_insets().left + (h_pad_l.settings)().padding as f32))
        .pr(move || px(reader_safe_insets().right + (h_pad_r.settings)().padding as f32))
        .items_center()
        .justify_center()
        .child(match columns {
            NovelColumns::Single => view()
                .flex_1()
                .w_full()
                .h_full()
                .child(render_single_slice(host, left, lightbox_src))
                .into_element(),
            NovelColumns::Double => {
                let h_left = host.clone();
                let h_div = host.clone();
                let h_right = host;
                view()
                    .flex_1()
                    .w_full()
                    .h_full()
                    .flex_row()
                    .gap(px(28.0))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .h_full()
                            .child(render_single_slice(h_left, left, lightbox_src)),
                    )
                    .child(view().w(px(1.0)).h_full().bg(move || h_div.border()))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .h_full()
                            .child(render_single_slice(h_right, right, lightbox_src)),
                    )
                    .into_element()
            }
        })
}

fn render_single_slice(
    host: NovelReaderHost,
    slice: Option<NovelPageSlice>,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    let Some(s) = slice else {
        return view().flex_1().into_element();
    };
    if s.blocks.len() == 1 && matches!(s.blocks[0], NovelBlock::Illustration { .. }) {
        return view()
            .flex_1()
            .h_full()
            .items_center()
            .justify_center()
            .child(render_novel_block(
                host,
                s.blocks[0].clone(),
                false,
                lightbox_src,
            ))
            .into_element();
    }
    let h_gap = host.clone();
    let mut col = view()
        .flex_1()
        .w_full()
        .gap(move || px((h_gap.settings)().paragraph_spacing as f32));
    for b in s.blocks {
        col = col.child(render_novel_block(host.clone(), b, false, lightbox_src));
    }
    col.into_element()
}

fn render_novel_block(
    host: NovelReaderHost,
    block: NovelBlock,
    indent_paragraph: bool,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    match block {
        NovelBlock::Heading { text: heading, .. } => {
            let h_fs = host.clone();
            let h_lh = host.clone();
            let h_fg = host;
            let fs = move || px((h_fs.settings)().font_size as f32 * 1.28);
            let lh = move || {
                let s = (h_lh.settings)();
                px(s.font_size as f32 * (s.line_height_pct as f32 / 100.0) * 1.25)
            };
            text(heading)
                .text_size(fs)
                .line_height(lh)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || h_fg.fg())
                .pb_2()
                .into_element()
        }
        NovelBlock::Paragraph { text: body, .. } => {
            let display = if indent_paragraph && !body.starts_with('\u{3000}') {
                format!("\u{3000}\u{3000}{body}")
            } else {
                body
            };
            let h_fs = host.clone();
            let h_lh = host.clone();
            let h_fg = host;
            let fs = move || px((h_fs.settings)().font_size as f32);
            let lh = move || LineHeight::Multiple((h_lh.settings)().line_height_pct as f32 / 100.0);
            text(display)
                .text_size(fs)
                .line_height(lh)
                .text_color(move || h_fg.fg())
                .into_element()
        }
        NovelBlock::Illustration { src, .. } => {
            untracked(|| (host.request_image)(&src));
            let src_get = src.clone();
            let src_click = src;
            let h_img = host;
            view()
                .w_full()
                .py_2()
                .items_center()
                .justify_center()
                .child(
                    button()
                        .on_press(move || lightbox_src.set(Some(src_click.clone())))
                        .accessibility_label(move || Some(tr("ReaderZoomIn")))
                        .rounded(radius)
                        .overflow_hidden()
                        .focus_visible(reader_focus_ring)
                        .child(dynamic(move || {
                            if let Some(img_src) = (h_img.image_src_for)(&src_get) {
                                image(img_src)
                                    .max_w(px(620.0))
                                    .max_h(px(460.0))
                                    .object_fit(ResizeMode::Contain)
                                    .into_element()
                            } else {
                                let hb = h_img.clone();
                                let hm = h_img.clone();
                                view()
                                    .w(px(220.0))
                                    .h(px(140.0))
                                    .rounded(radius)
                                    .border_1()
                                    .border_color(move || hb.border())
                                    .items_center()
                                    .justify_center()
                                    .child(reader_svg_icon(icons::IMAGE, 24.0, move || hm.muted()))
                                    .into_element()
                            }
                        })),
                )
                .into_element()
        }
    }
}
