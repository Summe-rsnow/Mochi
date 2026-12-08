//! Immersive native desktop novel reader with compositor-driven page-flip animations
//! (`Slide`, `Cover` with spine shadow, `Fade`, and `Scroll`), desktop single/double
//! column spreads, 5 eye-care themes, typography controls, inline illustration lightbox,
//! Traditional-to-Simplified conversion, and scoped keyboard shortcuts.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{color, icons, radius, MOTION_BASE_MS};
use nsh_base::{button, theme, PopoverEvent};
use nsh_core::element::desktop::{title_bar, WindowRef};
use nsh_core::element::ImageSrc;
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::hud::{
    reader_chapter_picker, reader_color, reader_dark, reader_focus_ring, reader_hint_tooltip,
    reader_icon_button, reader_icon_button_reactive_icon, reader_segmented_group,
    reader_segmented_item, reader_status_bar, reader_styled_popover, reader_toggle_switch,
    reader_window_controls,
};
use crate::i18n::tr;
use crate::models::{NovelReaderSettings, ReaderChapterInfo};
use crate::novel::{
    align_page_for_columns, convert_blocks, find_page_for_offset, paginate_blocks_with_margins,
    NovelBlock, NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset,
};

/// Host adapter connecting a local (`Mango`) or online (`Matcha`) store to [`novel_reader_screen`].
#[derive(Clone)]
pub struct NovelReaderHost {
    pub is_active: Rc<dyn Fn() -> bool>,
    pub loading: Rc<dyn Fn() -> bool>,
    pub error: Rc<dyn Fn() -> Option<String>>,
    pub blocks: Rc<dyn Fn() -> Vec<NovelBlock>>,
    pub char_offset: Rc<dyn Fn() -> usize>,
    pub set_char_offset: Rc<dyn Fn(usize)>,
    pub settings: Rc<dyn Fn() -> NovelReaderSettings>,
    pub set_page_mode: Rc<dyn Fn(NovelPageMode)>,
    pub set_theme: Rc<dyn Fn(NovelThemePreset)>,
    pub set_font_size: Rc<dyn Fn(u32)>,
    pub set_line_height_pct: Rc<dyn Fn(u32)>,
    pub set_padding: Rc<dyn Fn(u32)>,
    pub set_vertical_padding: Rc<dyn Fn(u32)>,
    pub set_paragraph_spacing: Rc<dyn Fn(u32)>,
    pub set_columns: Rc<dyn Fn(NovelColumns)>,
    pub set_convert_sc: Rc<dyn Fn(bool)>,
    pub show_status_bar: Rc<dyn Fn() -> bool>,
    pub set_show_status_bar: Rc<dyn Fn(bool)>,
    pub chapters: Rc<dyn Fn() -> Vec<ReaderChapterInfo>>,
    pub chapter_index: Rc<dyn Fn() -> usize>,
    pub prev_chapter: Rc<dyn Fn()>,
    pub next_chapter: Rc<dyn Fn()>,
    pub select_chapter: Rc<dyn Fn(usize, String)>,
    pub hud_visible: Rc<dyn Fn() -> bool>,
    pub toggle_hud: Rc<dyn Fn()>,
    pub chapter_picker_open: Rc<dyn Fn() -> bool>,
    pub set_chapter_picker_open: Rc<dyn Fn(bool)>,
    pub quick_settings_open: Rc<dyn Fn() -> bool>,
    pub set_quick_settings_open: Rc<dyn Fn(bool)>,
    pub close_popovers: Rc<dyn Fn() -> bool>,
    pub go_back: Rc<dyn Fn()>,
    pub image_src_for: Rc<dyn Fn(&str) -> Option<ImageSrc>>,
    pub request_image: Rc<dyn Fn(&str)>,
}

impl NovelReaderHost {
    fn bg(&self) -> AdaptiveColor {
        color((self.settings)().theme.bg_token())
    }

    fn fg(&self) -> AdaptiveColor {
        color((self.settings)().theme.fg_token())
    }

    fn muted(&self) -> AdaptiveColor {
        color((self.settings)().theme.muted_token())
    }

    fn border(&self) -> AdaptiveColor {
        color((self.settings)().theme.border_token())
    }
}

#[derive(Clone, PartialEq)]
struct SpreadSnapshot {
    left: NovelPageSlice,
    right: Option<NovelPageSlice>,
}

fn reader_safe_insets() -> bento::shell::SafeInsets {
    bento::shell::effective_safe_insets()
}

/// Immersive novel reader screen with page-flip animations.
pub fn novel_reader_screen(win: WindowRef, host: NovelReaderHost) -> impl IntoElement {
    let viewport_size = signal((960.0_f32, 680.0_f32));
    let page_idx = signal(0usize);
    let lightbox_src = signal(Option::<String>::None);

    let curr_x = animated_value(0.0);
    let curr_opacity = animated_value(1.0);
    let prev_x = animated_value(0.0);
    let prev_opacity = animated_value(0.0);
    let cover_out_x = animated_value(-10_000.0);
    let cover_out_opacity = animated_value(0.0);
    let prev_under_snap = signal(Option::<SpreadSnapshot>::None);
    let prev_over_snap = signal(Option::<SpreadSnapshot>::None);
    let anim_seq = signal(0u64);

    let h_blocks = host.clone();
    let effective_blocks = computed(move || {
        let raw = (h_blocks.blocks)();
        let sc = (h_blocks.settings)().convert_sc;
        convert_blocks(&raw, sc)
    });

    let h_cols = host.clone();
    let effective_columns = computed(move || {
        let s = (h_cols.settings)();
        let (vw, _) = viewport_size.get();
        if s.columns == NovelColumns::Double && vw >= 760.0 {
            NovelColumns::Double
        } else {
            NovelColumns::Single
        }
    });

    let h_pages = host.clone();
    let pages = computed(move || {
        let blocks = effective_blocks.get();
        let s = (h_pages.settings)();
        let (vw, vh) = viewport_size.get();
        let insets = reader_safe_insets();
        let usable_vw = (vw - insets.left - insets.right).max(200.0);
        let usable_vh = (vh - insets.top - insets.bottom).max(200.0);
        let cols = effective_columns.get();
        paginate_blocks_with_margins(
            &blocks,
            usable_vw,
            usable_vh,
            s.font_size as f32,
            s.line_height_pct as f32 / 100.0,
            s.paragraph_spacing as f32,
            s.padding as f32,
            s.vertical_padding as f32,
            cols,
        )
    });

    let h_align = host.clone();
    effect(move || {
        let list = pages.get();
        let cols = effective_columns.get();
        let offset = untracked(|| (h_align.char_offset)());
        if list.is_empty() {
            page_idx.set(0);
            return;
        }
        let target = align_page_for_columns(find_page_for_offset(&list, offset), cols, list.len());
        page_idx.set(target);
        if offset == usize::MAX {
            if let Some(slice) = list.get(target) {
                (h_align.set_char_offset)(slice.start_char_offset);
            }
        }
    });

    let trigger_flip = {
        let h_flip = host.clone();
        let curr_x = curr_x.clone();
        let curr_opacity = curr_opacity.clone();
        let prev_x = prev_x.clone();
        let prev_opacity = prev_opacity.clone();
        let cover_out_x = cover_out_x.clone();
        let cover_out_opacity = cover_out_opacity.clone();
        move |dir: i32| {
            let list = pages.get_untracked();
            if list.is_empty() {
                if dir > 0 {
                    (h_flip.next_chapter)();
                } else {
                    (h_flip.prev_chapter)();
                }
                return;
            }
            let cols = effective_columns.get_untracked();
            let step = if cols == NovelColumns::Double { 2 } else { 1 };
            let cur = page_idx.get_untracked();

            let next = if dir > 0 {
                if cur + step >= list.len() {
                    (h_flip.next_chapter)();
                    return;
                }
                align_page_for_columns(cur + step, cols, list.len())
            } else {
                if cur == 0 {
                    (h_flip.prev_chapter)();
                    return;
                }
                align_page_for_columns(cur.saturating_sub(step), cols, list.len())
            };

            let old_left = list.get(cur).cloned();
            let old_right = if cols == NovelColumns::Double {
                list.get(cur + 1).cloned()
            } else {
                None
            };

            page_idx.set(next);
            if let Some(slice) = list.get(next) {
                (h_flip.set_char_offset)(slice.start_char_offset);
            }

            let mode = (h_flip.settings)().page_mode;
            let instant = mode == NovelPageMode::Scroll || reduce_motion();
            let (vw, _) = viewport_size.get_untracked();
            let dist = vw.max(360.0);

            if instant {
                prev_under_snap.set(None);
                prev_over_snap.set(None);
                curr_x.set(0.0);
                curr_opacity.set(1.0);
                prev_x.set(0.0);
                prev_opacity.set(0.0);
                cover_out_x.set(-10_000.0);
                cover_out_opacity.set(0.0);
                return;
            }

            let snap = old_left.map(|left| SpreadSnapshot {
                left,
                right: old_right,
            });
            let d = dir as f32;

            let anim_end = match mode {
                NovelPageMode::Slide => {
                    prev_over_snap.set(None);
                    cover_out_x.set(-10_000.0);
                    cover_out_opacity.set(0.0);

                    prev_under_snap.set(snap);
                    prev_x.set(0.0);
                    prev_opacity.set(1.0);
                    let _ = prev_x.timing(-d * dist, MOTION_BASE_MS, Easing::EaseOut);

                    curr_x.set(d * dist);
                    curr_opacity.set(1.0);
                    Some(curr_x.timing(0.0, MOTION_BASE_MS, Easing::EaseOut))
                }
                NovelPageMode::Cover => {
                    if dir > 0 {
                        prev_under_snap.set(None);
                        prev_opacity.set(0.0);

                        curr_x.set(0.0);
                        curr_opacity.set(1.0);

                        prev_over_snap.set(snap);
                        cover_out_x.set(0.0);
                        cover_out_opacity.set(1.0);
                        Some(cover_out_x.timing(-dist, 260.0, Easing::EaseOut))
                    } else {
                        prev_over_snap.set(None);
                        cover_out_x.set(-10_000.0);
                        cover_out_opacity.set(0.0);

                        prev_under_snap.set(snap);
                        prev_x.set(0.0);
                        prev_opacity.set(1.0);

                        curr_x.set(-dist);
                        curr_opacity.set(1.0);
                        Some(curr_x.timing(0.0, 260.0, Easing::EaseOut))
                    }
                }
                NovelPageMode::Fade => {
                    prev_over_snap.set(None);
                    cover_out_x.set(-10_000.0);
                    cover_out_opacity.set(0.0);

                    prev_under_snap.set(snap);
                    prev_x.set(0.0);
                    prev_opacity.set(1.0);
                    let _ = prev_opacity.timing(0.0, 220.0, Easing::EaseOut);

                    curr_x.set(0.0);
                    curr_opacity.set(0.0);
                    Some(curr_opacity.timing(1.0, 220.0, Easing::EaseOut))
                }
                NovelPageMode::Scroll => None,
            };

            let seq = anim_seq.get_untracked().wrapping_add(1);
            anim_seq.set(seq);
            let prev_opacity_cleanup = prev_opacity.clone();
            let cover_out_x_cleanup = cover_out_x.clone();
            let cover_out_opacity_cleanup = cover_out_opacity.clone();
            if let Some(end) = anim_end {
                spawn(async move {
                    let _ = end.await;
                    if anim_seq.get_untracked() == seq {
                        prev_opacity_cleanup.set(0.0);
                        prev_under_snap.set(None);
                        cover_out_opacity_cleanup.set(0.0);
                        cover_out_x_cleanup.set(-10_000.0);
                        prev_over_snap.set(None);
                    }
                });
            }
        }
    };

    // Scoped keyboard shortcuts while active
    let h_active = host.clone();
    let in_novel = computed(move || (h_active.is_active)());
    let win_keys = win.clone();
    let h_keys = host.clone();
    let flip_next_key = trigger_flip.clone();
    let flip_prev_key = trigger_flip.clone();
    effect(move || {
        if !in_novel.get() {
            return;
        }
        let win_esc = win_keys.clone();
        let h_esc = h_keys.clone();
        on_key_with(
            "escape",
            KeyOptions {
                when: When::Always,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    lightbox_src.set(None);
                    return;
                }
                if (h_esc.close_popovers)() {
                    return;
                }
                if untracked(|| is_window_fullscreen(&win_esc)) {
                    set_window_fullscreen(&win_esc, false);
                    return;
                }
                (h_esc.go_back)();
            },
        );
        let win_fs = win_keys.clone();
        on_key_with(
            "f",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| toggle_window_fullscreen(&win_fs),
        );
        let flip_p = flip_prev_key.clone();
        on_key_with(
            "arrowleft",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_p(-1),
        );
        let flip_p2 = flip_prev_key.clone();
        on_key_with(
            "pageup",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_p2(-1),
        );
        let flip_n = flip_next_key.clone();
        on_key_with(
            "arrowright",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_n(1),
        );
        let flip_n2 = flip_next_key.clone();
        on_key_with(
            "space",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_n2(1),
        );
        let flip_n3 = flip_next_key.clone();
        on_key_with(
            "pagedown",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_n3(1),
        );
    });

    let flip_prev_btn = trigger_flip.clone();
    let flip_next_btn = trigger_flip.clone();
    let flip_wheel = trigger_flip.clone();
    let last_wheel_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let h_scroll_mode = host.clone();
    let is_scroll_mode = move || (h_scroll_mode.settings)().page_mode == NovelPageMode::Scroll;

    let h_wheel = host.clone();
    let h_bg = host.clone();
    let h_fg = host.clone();
    let h_loading = host.clone();
    let h_load_muted = host.clone();
    let h_body = host.clone();
    let h_top = host.clone();
    let h_bottom = host.clone();
    let h_lightbox = host;

    view()
        .flex_1()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(move || h_bg.bg())
        .text_color(move || h_fg.fg())
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            if w > 100.0 && h > 100.0 {
                let (ow, oh) = viewport_size.get_untracked();
                if (w - ow).abs() > 4.0 || (h - oh).abs() > 4.0 {
                    viewport_size.set((w, h));
                }
            }
        })
        .on_wheel(move |e: &WheelEvent| {
            let (dx, dy) = e.delta.xy();
            if e.modifiers.ctrl {
                if dy.abs() <= 0.001 {
                    return;
                }
                let cur = untracked(|| (h_wheel.settings)().font_size);
                let next = if dy < 0.0 {
                    cur.saturating_add(1).min(32)
                } else {
                    cur.saturating_sub(1).max(14)
                };
                if next != cur {
                    (h_wheel.set_font_size)(next);
                }
                return;
            }
            if untracked(|| (h_wheel.settings)().page_mode) != NovelPageMode::Scroll {
                let delta = if dx.abs() > dy.abs() { dx } else { dy };
                if delta.abs() <= 0.001 {
                    return;
                }
                let now = Instant::now();
                let allow = last_wheel_turn
                    .get()
                    .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(250));
                if allow {
                    last_wheel_turn.set(Some(now));
                    if delta > 0.0 {
                        flip_wheel(1);
                    } else {
                        flip_wheel(-1);
                    }
                }
            }
        })
        .child(
            when(
                move || (h_loading.loading)(),
                move || {
                    let hm = h_load_muted.clone();
                    view()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .child(
                            text(move || tr("NovelLoading"))
                                .text_sm()
                                .text_color(move || hm.muted()),
                        )
                },
            )
            .otherwise(move || {
                let h_err_check = h_body.clone();
                let h_err_text = h_body.clone();
                let h_surface = h_body.clone();
                let curr_x = curr_x.clone();
                let curr_opacity = curr_opacity.clone();
                let prev_x = prev_x.clone();
                let prev_opacity = prev_opacity.clone();
                let cover_out_x = cover_out_x.clone();
                let cover_out_opacity = cover_out_opacity.clone();
                let flip_p_zone = flip_prev_btn.clone();
                let flip_n_zone = flip_next_btn.clone();
                let is_scroll_mode = is_scroll_mode.clone();

                when(
                    move || (h_err_check.error)().is_some(),
                    move || {
                        let he = h_err_text.clone();
                        view()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .child(
                                text(move || (he.error)().unwrap_or_default())
                                    .text_sm()
                                    .text_color(move || theme().destructive),
                            )
                    },
                )
                .otherwise(move || {
                    let h_scroll = h_surface.clone();
                    let h_pag = h_surface.clone();
                    let curr_x = curr_x.clone();
                    let curr_opacity = curr_opacity.clone();
                    let prev_x = prev_x.clone();
                    let prev_opacity = prev_opacity.clone();
                    let cover_out_x = cover_out_x.clone();
                    let cover_out_opacity = cover_out_opacity.clone();
                    let flip_p_zone = flip_p_zone.clone();
                    let flip_n_zone = flip_n_zone.clone();

                    when(is_scroll_mode.clone(), move || {
                        novel_scroll_surface(
                            h_scroll.clone(),
                            effective_blocks,
                            pages,
                            page_idx,
                            lightbox_src,
                        )
                    })
                    .otherwise(move || {
                        novel_paginated_surface(
                            h_pag.clone(),
                            pages,
                            page_idx,
                            effective_columns,
                            prev_under_snap,
                            prev_over_snap,
                            curr_x.clone(),
                            curr_opacity.clone(),
                            prev_x.clone(),
                            prev_opacity.clone(),
                            cover_out_x.clone(),
                            cover_out_opacity.clone(),
                            lightbox_src,
                            flip_p_zone.clone(),
                            flip_n_zone.clone(),
                        )
                    })
                })
            }),
        )
        .child(novel_top_hud(win, h_top))
        .child(novel_bottom_hud(
            h_bottom.clone(),
            pages,
            page_idx,
            effective_columns,
            trigger_flip,
        ))
        .child({
            let h_sb_act = h_bottom.clone();
            let h_sb_vis = h_bottom.clone();
            let h_sb_txt = h_bottom.clone();
            let h_sb_col = h_bottom;
            reader_status_bar(
                Rc::new(move || (h_sb_act.is_active)()),
                Rc::new(move || (h_sb_vis.show_status_bar)() && !(h_sb_vis.hud_visible)()),
                Rc::new(move || {
                    let chs = (h_sb_txt.chapters)();
                    let ci = (h_sb_txt.chapter_index)();
                    let ch_name = chs.get(ci).map(|c| c.name.as_str()).unwrap_or("");
                    let total = pages.with(Vec::len);
                    let cur = if total == 0 {
                        0
                    } else {
                        (page_idx.get() + 1).min(total)
                    };
                    if ch_name.is_empty() {
                        format!("{cur} / {total}")
                    } else {
                        format!("{ch_name}  ·  {cur} / {total}")
                    }
                }),
                Rc::new(move || h_sb_col.muted()),
            )
        })
        .child(illustration_lightbox(h_lightbox, lightbox_src))
}

fn novel_scroll_surface(
    host: NovelReaderHost,
    blocks: Memo<Vec<NovelBlock>>,
    pages: Memo<Vec<NovelPageSlice>>,
    page_idx: Signal<usize>,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    let h_hud = host.clone();
    let h_vpad_top = host.clone();
    let h_vpad_bot = host.clone();
    let h_pad = host.clone();
    let h_gap = host.clone();
    let h_scroll = host.clone();
    let h_dyn = host;

    scroll()
        .flex_1()
        .h_full()
        .on_scroll(move |e: &ScrollEvent| {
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
        .child(
            view()
                .w_full()
                .items_center()
                .pt(move || {
                    px(reader_safe_insets().top + (h_vpad_top.settings)().vertical_padding as f32)
                })
                .pb(move || {
                    let insets = reader_safe_insets();
                    let base = (h_vpad_bot.settings)().vertical_padding as f32;
                    let reserve = if (h_vpad_bot.show_status_bar)() {
                        if bento::shell::is_mobile_platform() { 30.0 } else { 28.0 }
                    } else {
                        8.0
                    };
                    px(insets.bottom + base + reserve)
                })
                .on_press(move || (h_hud.toggle_hud)())
                .child(
                    view()
                        .w_full()
                        .px(move || px((h_pad.settings)().padding as f32))
                        .gap(move || px((h_gap.settings)().paragraph_spacing as f32))
                        .child(dynamic(move || {
                            let list = blocks.get();
                            if list.is_empty() {
                                let hm = h_dyn.clone();
                                return view()
                                    .py_12()
                                    .items_center()
                                    .child(
                                        text(move || tr("NovelEmptyChapter"))
                                            .text_sm()
                                            .text_color(move || hm.muted()),
                                    )
                                    .into_element();
                            }
                            let h_col_gap = h_dyn.clone();
                            let mut col = view()
                                .w_full()
                                .gap(move || px((h_col_gap.settings)().paragraph_spacing as f32));
                            for b in list {
                                col = col.child(render_novel_block(
                                    h_dyn.clone(),
                                    b,
                                    true,
                                    lightbox_src,
                                ));
                            }
                            col.into_element()
                        })),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn novel_paginated_surface(
    host: NovelReaderHost,
    pages: Memo<Vec<NovelPageSlice>>,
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
    let h_hud = host;

    view()
        .flex_1()
        .h_full()
        .relative()
        .overflow_hidden()
        .claim_touches(TouchClaim::on_move().capture().ask(move |req: &ClaimRequest| {
            let dx = req.event.gesture.delta.x.0.abs();
            let dy = req.event.gesture.delta.y.0.abs();
            if dx > 10.0 && dx > dy * 1.1 {
                req.claim();
            }
        }))
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            dm_touch_grant.set(true);
        })
        .on_responder_release(move |e: &ResponderEvent| {
            ss_touch_end.set(None);
            sl_touch_end.set(None);
            dm_touch_end.set(true);
            let dx = e.gesture.delta.x.0;
            let dy = e.gesture.delta.y.0;
            let vx = e.gesture.vx;
            if (dx.abs() >= 36.0 || vx.abs() >= 350.0) && dx.abs() > dy.abs() * 1.1 {
                let now = std::time::Instant::now();
                let allow = st_touch_end.get().is_none_or(|prev| {
                    now.duration_since(prev) >= std::time::Duration::from_millis(180)
                });
                if allow {
                    st_touch_end.set(Some(now));
                    let go_next = if dx.abs() >= 36.0 { dx < 0.0 } else { vx < 0.0 };
                    let fn_defer = fn_touch_end.clone();
                    let fp_defer = fp_touch_end.clone();
                    spawn(async move {
                        if go_next {
                            fn_defer(1);
                        } else {
                            fp_defer(-1);
                        }
                    });
                }
            }
        })
        .on_responder_terminate(move |_: &ResponderEvent| {
            ss_touch_term.set(None);
            sl_touch_term.set(None);
            dm_touch_term.set(false);
        })
        .on_press_down(move |e: &PressEvent| {
            let pos = (e.page_position.x.0, e.page_position.y.0);
            dm_down.set(false);
            ss_down.set(Some(pos));
            sl_down.set(Some(pos));
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if e.pressed_button == Some(MouseButton::Left) {
                if let Some((sx, sy)) = ss_move.get() {
                    let x = e.page_position.x.0;
                    let y = e.page_position.y.0;
                    sl_move.set(Some((x, y)));
                    if (x - sx).abs() > 8.0 || (y - sy).abs() > 8.0 {
                        dm_move.set(true);
                    }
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
        .pt(move || {
            px(reader_safe_insets().top + (h_vpad_top.settings)().vertical_padding as f32)
        })
        .pb(move || {
            let insets = reader_safe_insets();
            let base = (h_vpad_bot.settings)().vertical_padding as f32;
            let reserve = if (h_vpad_bot.show_status_bar)() {
                if bento::shell::is_mobile_platform() { 30.0 } else { 24.0 }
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
                    .child(
                        view()
                            .w(px(1.0))
                            .h_full()
                            .bg(move || h_div.border()),
                    )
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
            let h_fg = host;
            let fs = move || px((h_fs.settings)().font_size as f32 * 1.28);
            text(heading)
                .text_size(fs)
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
            let lh = move || {
                let s = (h_lh.settings)();
                px(s.font_size as f32 * (s.line_height_pct as f32 / 100.0))
            };
            text(display)
                .text_size(fs)
                .line_height(lh)
                .text_color(move || h_fg.fg())
                .into_element()
        }
        NovelBlock::Illustration { src, .. } => {
            (host.request_image)(&src);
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
                                    .child(
                                        svg(ImageSrc::svg_markup(icons::IMAGE))
                                            .size(px(24.0))
                                            .text_color(move || hm.muted()),
                                    )
                                    .into_element()
                            }
                        })),
                )
                .into_element()
        }
    }
}

fn novel_top_hud(win: WindowRef, host: NovelReaderHost) -> impl IntoElement {
    let h_vis = host.clone();
    let win_back = win.clone();
    let win_fs = win.clone();
    let win_fs_icon = win.clone();
    let win_fs_label = win.clone();
    let win_fs_tip = win.clone();
    let win_not_fs = win.clone();
    let win_ctrl = win;

    when(
        move || (h_vis.hud_visible)(),
        move || {
            let h_back = host.clone();
            let h_chs_len = host.clone();
            let h_cur_name = host.clone();
            let h_picker = host.clone();
            let h_prev_dis = host.clone();
            let h_prev = host.clone();
            let h_next_dis = host.clone();
            let h_next = host.clone();
            let h_settings = host.clone();

            let win_back = win_back.clone();
            let win_fs = win_fs.clone();
            let win_fs_icon = win_fs_icon.clone();
            let win_fs_label = win_fs_label.clone();
            let win_fs_tip = win_fs_tip.clone();
            let win_not_fs = win_not_fs.clone();
            let win_ctrl = win_ctrl.clone();

            let bar = view()
                .test_id("reader-hud-top")
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .z_index(20)
                .pt(move || px(reader_safe_insets().top))
                .h(move || px(reader_safe_insets().top + title_bar().top.0.max(48.0)))
                .pl(move || px(title_bar().left.0.max(reader_safe_insets().left) + 12.0))
                .pr(move || px(title_bar().right.0.max(reader_safe_insets().right) + 12.0))
                .flex_row()
                .items_center()
                .gap_2()
                .bg(move || reader_color("reader-overlay"))
                .border_b_1()
                .border_color(move || reader_color("reader-overlay-border"))
                .child(reader_icon_button(
                    icons::ARROW_LEFT,
                    move || Some(tr("ReaderBack")),
                    move || tr("ReaderBackToolTip"),
                    || false,
                    move || {
                        if untracked(|| is_window_fullscreen(&win_back)) {
                            set_window_fullscreen(&win_back, false);
                        }
                        (h_back.go_back)();
                    },
                ))
                .child(
                    view()
                        .window_drag(true)
                        .flex_1()
                        .min_w(px(0.0))
                        .h_full()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .child(reader_icon_button(
                            icons::CHEVRONS_LEFT,
                            move || Some(tr("ReaderPrevChapter")),
                            move || tr("ReaderPrevChapter"),
                            move || (h_prev_dis.chapter_index)() == 0,
                            move || (h_prev.prev_chapter)(),
                        ))
                        .child(
                            when(
                                move || (h_chs_len.chapters)().len() > 1,
                                move || novel_chapter_picker(h_picker.clone()),
                            )
                            .otherwise(move || {
                                let hn = h_cur_name.clone();
                                view().px_2().child(
                                    text(move || {
                                        let chs = (hn.chapters)();
                                        let idx = (hn.chapter_index)();
                                        chs.get(idx).map(|c| c.name.clone()).unwrap_or_default()
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .number_of_lines(1)
                                    .text_color(move || reader_color("reader-overlay-foreground")),
                                )
                            }),
                        )
                        .child(reader_icon_button(
                            icons::CHEVRONS_RIGHT,
                            move || Some(tr("ReaderNextChapter")),
                            move || tr("ReaderNextChapter"),
                            move || {
                                let total = (h_next_dis.chapters)().len();
                                total == 0 || (h_next_dis.chapter_index)() + 1 >= total
                            },
                            move || (h_next.next_chapter)(),
                        )),
                )
                .child(
                    view()
                        .window_drag(false)
                        .flex_shrink_0()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(novel_settings_popover(h_settings))
                        .child(when(
                            || !bento::shell::is_mobile_platform(),
                            move || {
                                let win_fs_icon = win_fs_icon.clone();
                                let win_fs_label = win_fs_label.clone();
                                let win_fs_tip = win_fs_tip.clone();
                                let win_fs = win_fs.clone();
                                reader_icon_button_reactive_icon(
                                    move || {
                                        if is_window_fullscreen(&win_fs_icon) {
                                            icons::MINIMIZE
                                        } else {
                                            icons::MAXIMIZE
                                        }
                                    },
                                    move || {
                                        Some(if is_window_fullscreen(&win_fs_label) {
                                            tr("ReaderExitFullscreen")
                                        } else {
                                            tr("ReaderFullscreen")
                                        })
                                    },
                                    move || {
                                        if is_window_fullscreen(&win_fs_tip) {
                                            tr("ReaderExitFullscreen")
                                        } else {
                                            tr("ReaderFullscreenToolTip")
                                        }
                                    },
                                    move || toggle_window_fullscreen(&win_fs),
                                )
                            },
                        ))
                        .child(when(
                            move || !is_window_fullscreen(&win_not_fs),
                            move || reader_window_controls(win_ctrl.clone()),
                        )),
                );

            if reduce_motion() {
                bar
            } else {
                let enter = motion().entering(MotionPreset::FadeInDown);
                bar.bind_motion(&enter)
            }
        },
    )
}

fn novel_chapter_picker(host: NovelReaderHost) -> impl IntoElement {
    let h_chs = Rc::clone(&host.chapters);
    let h_idx = Rc::clone(&host.chapter_index);
    let cur_name: Rc<dyn Fn() -> String> = Rc::new(move || {
        let chs = (h_chs)();
        let idx = (h_idx)();
        chs.get(idx).map(|c| c.name.clone()).unwrap_or_default()
    });
    reader_chapter_picker(
        host.chapters,
        host.chapter_index,
        cur_name,
        host.chapter_picker_open,
        host.set_chapter_picker_open,
        host.select_chapter,
    )
}

fn novel_settings_popover(host: NovelReaderHost) -> impl IntoElement {
    let h_toggle = host.clone();
    let h_open = host.clone();
    let h_open_change = host.clone();

    let trigger = view()
        .window_drag(false)
        .tooltip(reader_hint_tooltip(move || tr("ReaderSettings")))
        .child(
            button()
                .on_press(move || {
                    (h_toggle.set_quick_settings_open)(!(h_toggle.quick_settings_open)())
                })
                .accessibility_label(move || Some(tr("ReaderSettings")))
                .w(px(32.0))
                .h(px(32.0))
                .items_center()
                .justify_center()
                .rounded(radius)
                .hover(|s| s.bg(move || reader_dark(theme().secondary)))
                .focus_visible(reader_focus_ring)
                .child(
                    svg(ImageSrc::svg_markup(icons::TYPE))
                        .size(px(16.0))
                        .text_color(move || reader_color("reader-overlay-foreground")),
                ),
        );

    let theme_swatch = {
        let h_sw = host.clone();
        move |preset: NovelThemePreset, label_key: &'static str| {
            let h_set = h_sw.clone();
            let h_chk = h_sw.clone();
            button()
                .on_press(move || (h_set.set_theme)(preset))
                .flex_1()
                .h(px(28.0))
                .rounded(px(6.0))
                .items_center()
                .justify_center()
                .bg(move || color(preset.bg_token()))
                .border_1()
                .border_color(move || {
                    if (h_chk.settings)().theme == preset {
                        reader_dark(theme().primary)
                    } else {
                        color(preset.border_token())
                    }
                })
                .focus_visible(reader_focus_ring)
                .child(
                    text(move || tr(label_key))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || color(preset.fg_token())),
                )
        }
    };

    let stepper_row = |label_key: &'static str,
                       val_fn: Rc<dyn Fn() -> String>,
                       on_dec: Rc<dyn Fn()>,
                       on_inc: Rc<dyn Fn()>| {
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                text(move || tr(label_key))
                    .text_xs()
                    .text_color(move || reader_color("reader-overlay-muted")),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(reader_icon_button(
                        icons::MINUS,
                        move || Some(tr(label_key)),
                        move || tr(label_key),
                        || false,
                        move || on_dec(),
                    ))
                    .child(
                        text(move || val_fn())
                            .w(px(46.0))
                            .text_center()
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || reader_color("reader-overlay-foreground")),
                    )
                    .child(reader_icon_button(
                        icons::PLUS,
                        move || Some(tr(label_key)),
                        move || tr(label_key),
                        || false,
                        move || on_inc(),
                    )),
            )
    };

    let mode_btn = |mode: NovelPageMode, key: &'static str| {
        let hc = host.clone();
        let hs = host.clone();
        reader_segmented_item(
            move || (hc.settings)().page_mode == mode,
            move || tr(key),
            move || (hs.set_page_mode)(mode),
        )
    };

    let col_btn = |cols: NovelColumns, key: &'static str| {
        let hc = host.clone();
        let hs = host.clone();
        reader_segmented_item(
            move || (hc.settings)().columns == cols,
            move || tr(key),
            move || (hs.set_columns)(cols),
        )
    };

    let h_fs_v = host.clone();
    let h_fs_d = host.clone();
    let h_fs_i = host.clone();
    let h_lh_v = host.clone();
    let h_lh_d = host.clone();
    let h_lh_i = host.clone();
    let h_pd_v = host.clone();
    let h_pd_d = host.clone();
    let h_pd_i = host.clone();
    let h_vp_v = host.clone();
    let h_vp_d = host.clone();
    let h_vp_i = host.clone();
    let h_pg_v = host.clone();
    let h_pg_d = host.clone();
    let h_pg_i = host.clone();
    let h_sc_c = host.clone();
    let h_sc_s = host.clone();
    let h_sb_c = host.clone();
    let h_sb_s = host.clone();

    view().window_drag(false).child(
        reader_styled_popover()
            .open(move || Some((h_open.quick_settings_open)()))
            .on_open_change(move |ev: &PopoverEvent| {
                if let PopoverEvent::OpenChange(open, _) = ev {
                    (h_open_change.set_quick_settings_open)(*open);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::End)
            .popup_style(|s| {
                s.w(px(320.0))
                    .p_3p5()
                    .bg(move || reader_dark(theme().popover))
                    .border_1()
                    .border_color(move || reader_color("reader-overlay-border"))
                    .rounded(radius)
            })
            .trigger(trigger)
            .child(
                view()
                    .gap_3()
                    .child(
                        view()
                            .gap_1p5()
                            .child(
                                text(move || tr("NovelPageMode"))
                                    .text_xs()
                                    .text_color(move || reader_color("reader-overlay-muted")),
                            )
                            .child(
                                reader_segmented_group()
                                    .child(mode_btn(NovelPageMode::Slide, "NovelModeSlide"))
                                    .child(mode_btn(NovelPageMode::Cover, "NovelModeCover"))
                                    .child(mode_btn(NovelPageMode::Fade, "NovelModeFade"))
                                    .child(mode_btn(NovelPageMode::Scroll, "NovelModeScroll")),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(move || tr("NovelColumns"))
                                    .text_xs()
                                    .text_color(move || reader_color("reader-overlay-muted")),
                            )
                            .child(
                                reader_segmented_group()
                                    .child(col_btn(NovelColumns::Single, "NovelColumnsSingle"))
                                    .child(col_btn(NovelColumns::Double, "NovelColumnsDouble")),
                            ),
                    )
                    .child(
                        view()
                            .gap_1p5()
                            .child(
                                text(move || tr("NovelTheme"))
                                    .text_xs()
                                    .text_color(move || reader_color("reader-overlay-muted")),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .gap_1p5()
                                    .child(theme_swatch(NovelThemePreset::Paper, "NovelThemePaper"))
                                    .child(theme_swatch(NovelThemePreset::Sepia, "NovelThemeSepia"))
                                    .child(theme_swatch(NovelThemePreset::Green, "NovelThemeGreen"))
                                    .child(theme_swatch(NovelThemePreset::Slate, "NovelThemeSlate"))
                                    .child(theme_swatch(NovelThemePreset::Oled, "NovelThemeOled")),
                            ),
                    )
                    .child(stepper_row(
                        "NovelFontSize",
                        Rc::new(move || format!("{}pt", (h_fs_v.settings)().font_size)),
                        Rc::new(move || {
                            (h_fs_d.set_font_size)((h_fs_d.settings)().font_size.saturating_sub(1))
                        }),
                        Rc::new(move || (h_fs_i.set_font_size)((h_fs_i.settings)().font_size + 1)),
                    ))
                    .child(stepper_row(
                        "NovelLineHeight",
                        Rc::new(move || {
                            format!("{:.1}x", (h_lh_v.settings)().line_height_pct as f32 / 100.0)
                        }),
                        Rc::new(move || {
                            (h_lh_d.set_line_height_pct)(
                                (h_lh_d.settings)().line_height_pct.saturating_sub(10),
                            )
                        }),
                        Rc::new(move || {
                            (h_lh_i.set_line_height_pct)((h_lh_i.settings)().line_height_pct + 10)
                        }),
                    ))
                    .child(stepper_row(
                        "NovelPadding",
                        Rc::new(move || format!("{}px", (h_pd_v.settings)().padding)),
                        Rc::new(move || {
                            (h_pd_d.set_padding)((h_pd_d.settings)().padding.saturating_sub(4))
                        }),
                        Rc::new(move || (h_pd_i.set_padding)((h_pd_i.settings)().padding + 4)),
                    ))
                    .child(stepper_row(
                        "NovelVerticalPadding",
                        Rc::new(move || format!("{}px", (h_vp_v.settings)().vertical_padding)),
                        Rc::new(move || {
                            (h_vp_d.set_vertical_padding)(
                                (h_vp_d.settings)().vertical_padding.saturating_sub(4),
                            )
                        }),
                        Rc::new(move || {
                            (h_vp_i.set_vertical_padding)((h_vp_i.settings)().vertical_padding + 4)
                        }),
                    ))
                    .child(stepper_row(
                        "NovelParagraphSpacing",
                        Rc::new(move || format!("{}px", (h_pg_v.settings)().paragraph_spacing)),
                        Rc::new(move || {
                            (h_pg_d.set_paragraph_spacing)(
                                (h_pg_d.settings)().paragraph_spacing.saturating_sub(2),
                            )
                        }),
                        Rc::new(move || {
                            (h_pg_i.set_paragraph_spacing)(
                                (h_pg_i.settings)().paragraph_spacing + 2,
                            )
                        }),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(move || tr("NovelConvertSc"))
                                    .text_xs()
                                    .text_color(move || reader_color("reader-overlay-foreground")),
                            )
                            .child(reader_toggle_switch(
                                move || (h_sc_c.settings)().convert_sc,
                                move || Some(tr("NovelConvertSc")),
                                move |v| (h_sc_s.set_convert_sc)(v),
                            )),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(move || tr("ReaderStatusBar"))
                                    .text_xs()
                                    .text_color(move || reader_color("reader-overlay-foreground")),
                            )
                            .child(reader_toggle_switch(
                                move || (h_sb_c.show_status_bar)(),
                                move || Some(tr("ReaderStatusBar")),
                                move |v| (h_sb_s.set_show_status_bar)(v),
                            )),
                    ),
            ),
    )
}

fn novel_bottom_hud(
    host: NovelReaderHost,
    pages: Memo<Vec<NovelPageSlice>>,
    page_idx: Signal<usize>,
    columns: Memo<NovelColumns>,
    trigger_flip: impl Fn(i32) + Clone + 'static,
) -> impl IntoElement {
    let h_vis = host.clone();
    let fp = trigger_flip.clone();
    let fn_next = trigger_flip;
    when(
        move || (h_vis.hud_visible)(),
        move || {
            let h_ind = host.clone();
            let fp = fp.clone();
            let fn_next = fn_next.clone();
            view()
                .absolute()
                .bottom(move || px(reader_safe_insets().bottom + 14.0))
                .left_0()
                .right_0()
                .pl(move || px(reader_safe_insets().bottom_corner_horizontal().0))
                .pr(move || px(reader_safe_insets().bottom_corner_horizontal().1))
                .items_center()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(move || reader_color("reader-overlay"))
                        .border_1()
                        .border_color(move || reader_color("reader-overlay-border"))
                        .child(reader_icon_button(
                            icons::CHEVRON_LEFT,
                            move || Some(tr("ReaderPrev")),
                            move || tr("ReaderPrev"),
                            || false,
                            move || fp(-1),
                        ))
                        .child(
                            text(move || {
                                let total = pages.with(Vec::len);
                                if total == 0 {
                                    return "0 / 0".to_owned();
                                }
                                let cur = page_idx.get().min(total.saturating_sub(1));
                                if (h_ind.settings)().page_mode == NovelPageMode::Scroll {
                                    format!("{} / {total}", cur + 1)
                                } else if columns.get() == NovelColumns::Double && cur + 1 < total {
                                    format!("{}-{} / {total}", cur + 1, cur + 2)
                                } else {
                                    format!("{} / {total}", cur + 1)
                                }
                            })
                            .px_2()
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || reader_color("reader-overlay-foreground")),
                        )
                        .child(reader_icon_button(
                            icons::CHEVRON_RIGHT,
                            move || Some(tr("ReaderNext")),
                            move || tr("ReaderNext"),
                            || false,
                            move || fn_next(1),
                        )),
                )
        },
    )
}

fn illustration_lightbox(
    host: NovelReaderHost,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    when(
        move || lightbox_src.get().is_some(),
        move || {
            let h_img = host.clone();
            view()
                .absolute()
                .inset_0()
                .bg(move || reader_dark(color("scrim")))
                .items_center()
                .justify_center()
                .p_6()
                .gap_3()
                .on_press(move || lightbox_src.set(None))
                .child(dynamic(move || {
                    if let Some(src) = lightbox_src.get() {
                        if let Some(img) = (h_img.image_src_for)(&src) {
                            return image(img)
                                .max_w(relative(0.92))
                                .max_h(relative(0.86))
                                .object_fit(ResizeMode::Contain)
                                .into_element();
                        }
                    }
                    view().into_element()
                }))
                .child(
                    text(move || tr("NovelTapToClose"))
                        .text_xs()
                        .text_color(move || reader_color("reader-overlay-muted")),
                )
        },
    )
}
