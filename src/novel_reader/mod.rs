//! Immersive native desktop novel reader with compositor-driven page-flip animations
//! (`Slide`, `Cover` with spine shadow, `Fade`, and `Scroll`), desktop single/double
//! column spreads, 5 eye-care themes, typography controls, inline illustration lightbox,
//! Traditional-to-Simplified conversion, and scoped keyboard shortcuts.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::motion::{NAVIGATION_MS, is_reduced_motion};
use bento::shell::{
    bind_aux_navigation, is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen,
};
use bento::ui::color;
use nsh_base::theme;
use nsh_core::element::ImageSrc;
use nsh_core::element::desktop::WindowRef;
use nsh_core::keymap::When;
use nsh_core::platform::Lifecycle;
use nsh_core::prelude::*;

use crate::hud::reader_status_bar;
use crate::i18n::tr;
use crate::models::{
    NovelReaderSettings, ReaderChapterInfo, ReaderImageHooks, reader_orientation_lock,
    set_reader_orientation_lock,
};
use crate::novel::{
    NovelBlock, NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset,
    align_page_for_columns, convert_blocks, find_page_for_offset, paginate_blocks_with_reserve,
};

mod hud;
mod surface;

use hud::{illustration_lightbox, novel_bottom_hud, novel_top_hud};
use surface::{novel_paginated_surface, novel_scroll_surface};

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
    /// Jumps to the previous chapter/volume at page 1 (used by top HUD toolbar controls).
    pub prev_chapter: Rc<dyn Fn()>,
    /// Jumps to the previous chapter/volume at its last page (used by manual backward page turns).
    /// Falls back to [`Self::prev_chapter`] when `None`.
    pub prev_chapter_at_end: Option<Rc<dyn Fn()>>,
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
    pub(super) fn bg(&self) -> AdaptiveColor {
        color((self.settings)().theme.bg_token())
    }

    pub(super) fn fg(&self) -> AdaptiveColor {
        color((self.settings)().theme.fg_token())
    }

    pub(super) fn muted(&self) -> AdaptiveColor {
        color((self.settings)().theme.muted_token())
    }

    pub(super) fn border(&self) -> AdaptiveColor {
        color((self.settings)().theme.border_token())
    }

    pub(super) fn go_prev_chapter_at_end(&self) {
        if let Some(f) = &self.prev_chapter_at_end {
            f();
        } else {
            (self.prev_chapter)();
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct SpreadSnapshot {
    pub(super) left: NovelPageSlice,
    pub(super) right: Option<NovelPageSlice>,
}

pub(super) fn reader_safe_insets() -> bento::shell::SafeInsets {
    bento::shell::effective_safe_insets()
}

/// Immersive novel reader screen with page-flip animations.
pub fn novel_reader_screen(win: WindowRef, host: NovelReaderHost) -> impl IntoElement {
    novel_reader_screen_with_hooks(win, host, ReaderImageHooks::default())
}

/// Immersive novel reader screen wired with optional §06 lifecycle & image-budget hooks.
pub fn novel_reader_screen_with_hooks(
    win: WindowRef,
    host: NovelReaderHost,
    hooks: ReaderImageHooks,
) -> impl IntoElement {
    let viewport_size = signal((960.0_f32, 680.0_f32));
    let page_idx = signal(0usize);
    let lightbox_src = signal(Option::<String>::None);
    let scroll_ref = element_ref();
    let scroll_viewport_h = stored(0.0_f32);
    let scroll_content_h = stored(0.0_f32);
    let pending_scroll_restore = Rc::new(Cell::new(false));
    let suppress_scroll_until: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));

    // §06 image/lifecycle hooks: cancel chapter work on switch/unmount & pause on background.
    let h_life_act = host.clone();
    let prefetch_paused =
        computed(move || !(h_life_act.is_active)() || lifecycle() == Lifecycle::Background);
    if let Some(on_ch) = hooks.on_chapter_change.clone() {
        let h_ch_hook = host.clone();
        let on_ch_clean = Rc::clone(&on_ch);
        let last_ch = Cell::new(untracked(|| (h_ch_hook.chapter_index)()));
        effect(move || {
            let idx = (h_ch_hook.chapter_index)();
            if last_ch.replace(idx) != idx {
                on_ch(idx);
            }
        });
        let h_ch_drop = host.clone();
        cleanup(move || on_ch_clean(untracked(|| (h_ch_drop.chapter_index)())));
    }
    if hooks.on_prefetch_paused.is_some() || hooks.on_background_trim.is_some() {
        let on_pause = hooks.on_prefetch_paused.clone();
        let on_trim = hooks.on_background_trim;
        let was_paused = Cell::new(false);
        effect(move || {
            let paused = prefetch_paused.get();
            if let Some(cb) = &on_pause {
                cb(paused);
            }
            if paused && !was_paused.replace(true) {
                if let Some(trim) = &on_trim {
                    trim();
                }
            } else if !paused {
                was_paused.set(false);
            }
        });
    }
    if let Some(ext_lock) = hooks.orientation_lock {
        untracked(|| set_reader_orientation_lock(ext_lock()));
    }
    if let Some(on_lock_change) = hooks.on_orientation_lock_change {
        let last_sent = Cell::new(untracked(reader_orientation_lock));
        effect(move || {
            let cur = reader_orientation_lock();
            if last_sent.replace(cur) != cur {
                on_lock_change(cur);
            }
        });
    }

    let curr_x = animated_value(0.0);
    let curr_opacity = animated_value(1.0);
    let prev_x = animated_value(0.0);
    let prev_opacity = animated_value(0.0);
    let cover_out_x = animated_value(-10_000.0);
    let cover_out_opacity = animated_value(0.0);
    let prev_under_snap = signal(Option::<SpreadSnapshot>::None);
    let prev_over_snap = signal(Option::<SpreadSnapshot>::None);
    let anim_seq = signal(0u64);

    let h_chs_memo = host.clone();
    let chapters_memo = computed(move || (h_chs_memo.chapters)());
    let chapter_count_memo = computed(move || chapters_memo.with(Vec::len));

    let h_sc = host.clone();
    let convert_sc = computed(move || (h_sc.settings)().convert_sc);
    let h_cols_setting = host.clone();
    let columns_setting = computed(move || (h_cols_setting.settings)().columns);
    let h_page_mode = host.clone();
    let page_mode = computed(move || (h_page_mode.settings)().page_mode);
    let h_layout = host.clone();
    let layout_settings = computed(move || {
        let s = (h_layout.settings)();
        (
            s.font_size,
            s.line_height_pct,
            s.paragraph_spacing,
            s.padding,
            s.vertical_padding,
        )
    });

    let h_blocks = host.clone();
    let effective_blocks = computed(move || {
        let raw = (h_blocks.blocks)();
        convert_blocks(&raw, convert_sc.get())
    });

    let effective_columns = computed(move || {
        let (vw, _) = viewport_size.get();
        if columns_setting.get() == NovelColumns::Double && vw >= 760.0 {
            NovelColumns::Double
        } else {
            NovelColumns::Single
        }
    });

    let h_pages = host.clone();
    let pages = computed(move || {
        let blocks = effective_blocks.get();
        let (font_size, line_height_pct, paragraph_spacing, padding, vertical_padding) =
            layout_settings.get();
        let (vw, vh) = viewport_size.get();
        let insets = reader_safe_insets();
        let usable_vw = (vw - insets.left - insets.right).max(200.0);
        let usable_vh = (vh - insets.top - insets.bottom).max(200.0);
        let cols = effective_columns.get();
        let bottom_reserve = if (h_pages.show_status_bar)() {
            if bento::shell::is_mobile_platform() {
                30.0
            } else {
                24.0
            }
        } else {
            4.0
        };
        paginate_blocks_with_reserve(
            &blocks,
            usable_vw,
            usable_vh,
            font_size as f32,
            line_height_pct as f32 / 100.0,
            paragraph_spacing as f32,
            padding as f32,
            vertical_padding as f32,
            bottom_reserve,
            cols,
        )
    });

    let h_align = host.clone();
    let scroll_ref_align = scroll_ref;
    let pending_restore_align = Rc::clone(&pending_scroll_restore);
    let suppress_align = Rc::clone(&suppress_scroll_until);
    effect(move || {
        let list = pages.get();
        let cols = effective_columns.get();
        let is_scroll = page_mode.get() == NovelPageMode::Scroll;
        let offset = untracked(|| (h_align.char_offset)());
        if list.is_empty() {
            page_idx.set(0);
            pending_restore_align.set(false);
            return;
        }
        let target = align_page_for_columns(find_page_for_offset(&list, offset), cols, list.len());
        page_idx.set(target);
        if offset == usize::MAX
            && let Some(slice) = list.get(target)
        {
            (h_align.set_char_offset)(slice.start_char_offset);
        }
        if is_scroll {
            pending_restore_align.set(true);
            let max_scroll = (scroll_content_h.get() - scroll_viewport_h.get()).max(0.0);
            if max_scroll > 1.0 && list.len() > 1 {
                let ratio = (target as f32 / (list.len() - 1) as f32).clamp(0.0, 1.0);
                suppress_align.set(Some(Instant::now() + Duration::from_millis(80)));
                scroll_ref_align.scroll_to(point(px(0.0), px(ratio * max_scroll)), false);
            }
        } else {
            pending_restore_align.set(false);
        }
    });

    let h_reset_ch = host.clone();
    effect(move || {
        let _ = (h_reset_ch.chapter_index)();
        scroll_viewport_h.replace(0.0);
        scroll_content_h.replace(0.0);
    });

    let trigger_flip = {
        let h_flip = host.clone();
        let scroll_ref_flip = scroll_ref;
        let suppress_flip = Rc::clone(&suppress_scroll_until);
        move |dir: i32| {
            let list = pages.get_untracked();
            if list.is_empty() {
                if dir > 0 {
                    (h_flip.next_chapter)();
                } else {
                    h_flip.go_prev_chapter_at_end();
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
                    h_flip.go_prev_chapter_at_end();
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
            if mode == NovelPageMode::Scroll {
                let max_scroll = (scroll_content_h.get() - scroll_viewport_h.get()).max(0.0);
                if max_scroll > 1.0 && list.len() > 1 {
                    let ratio = (next as f32 / (list.len() - 1) as f32).clamp(0.0, 1.0);
                    let reduced = is_reduced_motion();
                    let suppress_ms = if reduced { 80 } else { 300 };
                    suppress_flip.set(Some(Instant::now() + Duration::from_millis(suppress_ms)));
                    scroll_ref_flip.scroll_to(point(px(0.0), px(ratio * max_scroll)), !reduced);
                }
            }
            let instant = mode == NovelPageMode::Scroll || is_reduced_motion();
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
                    let _ = prev_x.timing(-d * dist, NAVIGATION_MS, Easing::EaseOut);

                    curr_x.set(d * dist);
                    curr_opacity.set(1.0);
                    Some(curr_x.timing(0.0, NAVIGATION_MS, Easing::EaseOut))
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
            let prev_opacity_cleanup = prev_opacity;
            let cover_out_x_cleanup = cover_out_x;
            let cover_out_opacity_cleanup = cover_out_opacity;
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
                when: When::Auto,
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
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    return;
                }
                toggle_window_fullscreen(&win_fs);
            },
        );
        let flip_p = flip_prev_key.clone();
        on_key_with(
            "arrowleft",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    return;
                }
                flip_p(-1);
            },
        );
        let flip_p2 = flip_prev_key.clone();
        on_key_with(
            "pageup",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    return;
                }
                flip_p2(-1);
            },
        );
        let flip_n = flip_next_key.clone();
        on_key_with(
            "arrowright",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    return;
                }
                flip_n(1);
            },
        );
        let flip_n2 = flip_next_key.clone();
        on_key_with(
            "space",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    return;
                }
                flip_n2(1);
            },
        );
        let flip_n3 = flip_next_key.clone();
        on_key_with(
            "pagedown",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    return;
                }
                flip_n3(1);
            },
        );
    });

    let flip_prev_btn = trigger_flip.clone();
    let flip_next_btn = trigger_flip.clone();
    let flip_wheel = trigger_flip.clone();
    let last_wheel_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let is_scroll_mode = move || page_mode.get() == NovelPageMode::Scroll;

    let h_wheel = host.clone();
    let h_bg = host.clone();
    let h_fg = host.clone();
    let h_loading = host.clone();
    let h_load_muted = host.clone();
    let h_body = host.clone();
    let h_top = host.clone();
    let h_bottom = host.clone();
    let h_lightbox = host.clone();
    let h_aux_back = host;

    let canvas = view()
        .test_id("novel-reader-canvas")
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
                    view().flex_1().items_center().justify_center().child(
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
                let scroll_ref_body = scroll_ref;
                let pending_body = Rc::clone(&pending_scroll_restore);
                let suppress_body = Rc::clone(&suppress_scroll_until);
                let curr_x = curr_x;
                let curr_opacity = curr_opacity;
                let prev_x = prev_x;
                let prev_opacity = prev_opacity;
                let cover_out_x = cover_out_x;
                let cover_out_opacity = cover_out_opacity;
                let flip_p_zone = flip_prev_btn.clone();
                let flip_n_zone = flip_next_btn.clone();

                when(
                    move || (h_err_check.error)().is_some(),
                    move || {
                        let he = h_err_text.clone();
                        let he_col = h_err_text.clone();
                        view().flex_1().items_center().justify_center().p_6().child(
                            text(move || (he.error)().unwrap_or_default())
                                .text_sm()
                                .text_color(move || {
                                    if (he_col.settings)().theme.is_dark() {
                                        AdaptiveColor::from(theme().destructive.dark)
                                    } else {
                                        AdaptiveColor::from(theme().destructive.light)
                                    }
                                }),
                        )
                    },
                )
                .otherwise(move || {
                    let h_scroll = h_surface.clone();
                    let h_pag = h_surface.clone();
                    let curr_x = curr_x;
                    let curr_opacity = curr_opacity;
                    let prev_x = prev_x;
                    let prev_opacity = prev_opacity;
                    let cover_out_x = cover_out_x;
                    let cover_out_opacity = cover_out_opacity;
                    let flip_p_zone = flip_p_zone.clone();
                    let flip_n_zone = flip_n_zone.clone();

                    let scroll_ref_surface = scroll_ref_body;
                    let pending_restore_surface = Rc::clone(&pending_body);
                    let suppress_surface = Rc::clone(&suppress_body);
                    when(is_scroll_mode, move || {
                        let h_ch_key = h_scroll.clone();
                        let h_scroll_inner = h_scroll.clone();
                        let pending_inner = Rc::clone(&pending_restore_surface);
                        let suppress_inner = Rc::clone(&suppress_surface);
                        // Key novel_scroll_surface per chapter so NSH mounts a fresh List
                        // instead of carrying over the previous chapter's scroll offset.
                        dynamic(move || {
                            let ch_idx = (h_ch_key.chapter_index)();
                            view()
                                .key(format!("novel-scroll-ch-{ch_idx}"))
                                .flex_1()
                                .w_full()
                                .h_full()
                                .child(novel_scroll_surface(
                                    h_scroll_inner.clone(),
                                    effective_blocks,
                                    pages,
                                    page_idx,
                                    lightbox_src,
                                    scroll_ref_surface,
                                    scroll_viewport_h,
                                    scroll_content_h,
                                    Rc::clone(&pending_inner),
                                    Rc::clone(&suppress_inner),
                                ))
                                .into_element()
                        })
                    })
                    .otherwise(move || {
                        novel_paginated_surface(
                            h_pag.clone(),
                            pages,
                            chapter_count_memo,
                            page_idx,
                            effective_columns,
                            prev_under_snap,
                            prev_over_snap,
                            curr_x,
                            curr_opacity,
                            prev_x,
                            prev_opacity,
                            cover_out_x,
                            cover_out_opacity,
                            lightbox_src,
                            flip_p_zone.clone(),
                            flip_n_zone.clone(),
                        )
                    })
                })
            }),
        )
        .child(novel_top_hud(win, h_top, chapters_memo, chapter_count_memo))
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
                    let ci = (h_sb_txt.chapter_index)();
                    let ch_name = chapters_memo
                        .with(|chs| chs.get(ci).map(|c| c.name.clone()).unwrap_or_default());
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
        .child(illustration_lightbox(h_lightbox, lightbox_src));

    bind_aux_navigation(canvas, move || (h_aux_back.go_back)(), || {})
}
