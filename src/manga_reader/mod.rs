//! Immersive distraction-free comic/manga reader (`Scroll` & `PageFlip` modes,
//! single/double spread with RTL support, zoom & drag pan, floating HUD,
//! Chapter Picker, Quick Settings & Page Jump popovers, and scoped keyboard shortcuts).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::motion::{drag_release_spring, is_reduced_motion};
use bento::shell::{
    bind_aux_navigation, is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen,
};
use bento::ui::icons;
use nsh_base::theme;
use nsh_core::element::ImageSrc;
use nsh_core::element::desktop::WindowRef;
use nsh_core::keymap::When;
use nsh_core::platform::Lifecycle;
use nsh_core::prelude::*;

use crate::hud::{reader_color, reader_dark, reader_status_bar, reader_svg_icon};
use crate::i18n::tr;
use crate::models::{
    FitMode, PageLayout, ReaderChapterInfo, ReaderImageHooks, ReadingMode, reader_orientation_lock,
    set_reader_orientation_lock,
};

mod hud;
mod pageflip;
mod scroll;

use hud::{hud_bottom_pill, hud_top_bar};
use pageflip::pageflip_reader_view;
use scroll::scroll_reader_view;

/// Host adapter connecting a local (`Mango`) or online (`Matcha`) store to [`manga_reader_screen`].
#[derive(Clone)]
pub struct MangaReaderHost {
    pub is_active: Rc<dyn Fn() -> bool>,
    pub loading: Rc<dyn Fn() -> bool>,
    pub error: Option<Rc<dyn Fn() -> Option<String>>>,
    pub images: Rc<dyn Fn() -> Vec<String>>,
    pub image_src: Rc<dyn Fn(usize) -> Option<ImageSrc>>,
    pub request_image: Rc<dyn Fn(&str)>,
    pub page: Rc<dyn Fn() -> usize>,
    pub set_page: Rc<dyn Fn(usize)>,
    /// Visual-left navigation action: hosts step backward in LTR mode and forward when `rtl` is `true`.
    pub prev_page: Rc<dyn Fn()>,
    /// Visual-right navigation action: hosts step forward in LTR mode and backward when `rtl` is `true`.
    pub next_page: Rc<dyn Fn()>,
    pub mode: Rc<dyn Fn() -> ReadingMode>,
    pub set_mode: Rc<dyn Fn(ReadingMode)>,
    pub layout: Rc<dyn Fn() -> PageLayout>,
    pub set_layout: Rc<dyn Fn(PageLayout)>,
    pub fit_mode: Rc<dyn Fn() -> FitMode>,
    pub set_fit_mode: Rc<dyn Fn(FitMode)>,
    pub rtl: Rc<dyn Fn() -> bool>,
    pub set_rtl: Rc<dyn Fn(bool)>,
    pub chapters: Rc<dyn Fn() -> Vec<ReaderChapterInfo>>,
    pub chapter_index: Rc<dyn Fn() -> usize>,
    pub current_chapter_name: Rc<dyn Fn() -> String>,
    pub has_prev_chapter: Rc<dyn Fn() -> bool>,
    pub has_next_chapter: Rc<dyn Fn() -> bool>,
    /// Jumps to the previous chapter at page 1 (used by top HUD toolbar controls).
    pub prev_chapter: Rc<dyn Fn()>,
    /// Jumps to the previous chapter at its last page (used by manual scroll/pull-up transitions).
    /// Falls back to [`Self::prev_chapter`] when `None`.
    pub prev_chapter_at_end: Option<Rc<dyn Fn()>>,
    pub next_chapter: Rc<dyn Fn()>,
    pub go_to_chapter: Rc<dyn Fn(usize)>,
    pub hud_visible: Rc<dyn Fn() -> bool>,
    pub toggle_hud: Rc<dyn Fn()>,
    pub chapter_picker_open: Rc<dyn Fn() -> bool>,
    pub set_chapter_picker_open: Rc<dyn Fn(bool)>,
    pub quick_settings_open: Rc<dyn Fn() -> bool>,
    pub set_quick_settings_open: Rc<dyn Fn(bool)>,
    pub close_popovers: Rc<dyn Fn() -> bool>,
    pub go_back: Rc<dyn Fn()>,
    pub show_status_bar: Rc<dyn Fn() -> bool>,
    pub set_show_status_bar: Rc<dyn Fn(bool)>,
    pub scroll_gap: Rc<dyn Fn() -> bool>,
    pub set_scroll_gap: Rc<dyn Fn(bool)>,
    pub save_image: Option<Rc<dyn Fn(usize)>>,
}

impl MangaReaderHost {
    pub(super) fn is_scroll(&self) -> bool {
        (self.mode)() == ReadingMode::Scroll
    }

    pub(super) fn is_double(&self) -> bool {
        (self.mode)() == ReadingMode::PageFlip && (self.layout)() == PageLayout::Double
    }

    pub(super) fn go_prev_chapter_at_end(&self) {
        if let Some(f) = &self.prev_chapter_at_end {
            f();
        } else {
            (self.prev_chapter)();
        }
    }

    pub(super) fn page_image_src_or_request(&self, index: usize) -> ImageSrc {
        if let Some(src) = (self.image_src)(index) {
            return src;
        }
        untracked(|| {
            if let Some(path) = (self.images)().get(index) {
                (self.request_image)(path);
            }
        });
        ImageSrc::from("")
    }
}

pub(super) fn clamp_zoom(z: f32) -> f32 {
    z.clamp(0.5, 3.0)
}

pub(super) fn fit_width_for_scroll(fit: FitMode, vw: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Width => px((vw * zoom).max(160.0)).into(),
        FitMode::Best => px((vw.min(980.0) * zoom).max(160.0)).into(),
        FitMode::Height | FitMode::Actual => Length::Auto,
    }
}

pub(super) fn fit_height_for_scroll(fit: FitMode, vh: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Height => px((vh * zoom).max(160.0)).into(),
        FitMode::Width | FitMode::Best | FitMode::Actual => Length::Auto,
    }
}

pub(super) fn fit_max_width_for_scroll(fit: FitMode, vw: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Height => px((vw * zoom).max(160.0)).into(),
        FitMode::Width | FitMode::Best | FitMode::Actual => Length::Auto,
    }
}

pub(super) fn reader_safe_insets() -> bento::shell::SafeInsets {
    bento::shell::effective_safe_insets()
}

/// Full-bleed immersive comic/manga reader supporting Scroll & PageFlip modes.
pub fn manga_reader_screen(win: WindowRef, host: MangaReaderHost) -> impl IntoElement {
    manga_reader_screen_with_hooks(win, host, ReaderImageHooks::default())
}

/// Full-bleed immersive comic/manga reader wired with optional §06 lifecycle & image-budget hooks.
pub fn manga_reader_screen_with_hooks(
    win: WindowRef,
    host: MangaReaderHost,
    hooks: ReaderImageHooks,
) -> impl IntoElement {
    let viewport = signal((960.0_f32, 700.0_f32));
    let zoom = signal(1.0_f32);
    let pan = signal((0.0_f32, 0.0_f32));
    let page_jump_open = signal(false);
    let page_jump_draft = signal(String::new());
    let scroll_list_ref = element_ref();
    let scroll_offset_y = stored(0.0_f32);
    let at_top: Rc<Cell<bool>> = Rc::new(Cell::new(true));
    let at_bottom: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let raw_pull_y = animated_value(0.0);
    // Signed accumulator: >0 = scrolling down at bottom (next chapter), <0 = scrolling up at top (prev chapter)
    let wheel_overscroll: Rc<Cell<f32>> = Rc::new(Cell::new(0.0));
    let last_wheel_overscroll: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let wheel_reset_gen: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let wheel_prev_ready = signal(false);
    let wheel_overscroll_ready = signal(false);
    let last_wheel_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));

    // §06 image/lifecycle hooks: cancel stale chapter decodes, pause prefetch & trim on background.
    let h_pf_act = host.clone();
    let prefetch_paused =
        computed(move || !(h_pf_act.is_active)() || lifecycle() == Lifecycle::Background);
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
        let on_trim = hooks.on_background_trim.clone();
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
    let prioritize_visible = hooks.prioritize_visible;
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

    let pull_reduced = raw_pull_y;
    effect(move || {
        if is_reduced_motion() {
            pull_reduced.set(0.0);
        }
    });

    let h_imgs_memo = host.clone();
    let images_memo = computed(move || (h_imgs_memo.images)());
    let image_count_memo = computed(move || images_memo.with(Vec::len));
    let h_chs_memo = host.clone();
    let chapter_count_memo = computed(move || (h_chs_memo.chapters)().len());

    // Reset scroll/overscroll state whenever chapter changes
    let h_reset_ch = host.clone();
    let at_top_reset = Rc::clone(&at_top);
    let at_bot_reset = Rc::clone(&at_bottom);
    let wheel_os_reset = Rc::clone(&wheel_overscroll);
    let pull_reset = raw_pull_y;
    effect(move || {
        let _ = (h_reset_ch.chapter_index)();
        scroll_offset_y.replace(0.0);
        let start_page = untracked(|| (h_reset_ch.page)());
        let total = image_count_memo.get_untracked();
        at_top_reset.set(start_page == 0);
        at_bot_reset.set(total > 0 && start_page + 1 >= total);
        wheel_os_reset.set(0.0);
        wheel_prev_ready.set(false);
        wheel_overscroll_ready.set(false);
        pull_reset.set(0.0);
    });

    // Reset pan whenever page or chapter changes
    let h_reset = host.clone();
    effect(move || {
        let _ = (h_reset.chapter_index)();
        let _ = (h_reset.page)();
        pan.set((0.0, 0.0));
    });

    // Scoped reader keyboard shortcuts active only while host.is_active() is true.
    let h_act = host.clone();
    let in_reader = computed(move || (h_act.is_active)());
    {
        let win = win.clone();
        let h_keys = host.clone();
        effect(move || {
            if !in_reader.get() {
                return;
            }
            let repeat_opts = KeyOptions {
                repeat: true,
                ..Default::default()
            };

            let win_esc = win.clone();
            let h_esc = h_keys.clone();
            on_key_with(
                "escape",
                KeyOptions {
                    when: When::Auto,
                    ..Default::default()
                },
                move |_| {
                    if page_jump_open.get_untracked() {
                        page_jump_open.set(false);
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

            let win_f = win.clone();
            on_key("f", move |_| {
                toggle_window_fullscreen(&win_f);
            });

            let list_left = scroll_list_ref;
            let h_left = h_keys.clone();
            on_key_with("left", repeat_opts, move |_| {
                if h_left.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = (scroll_offset_y.get() - step).max(0.0);
                    scroll_offset_y.replace(next);
                    list_left.scroll_to(point(px(0.0), px(next)), !is_reduced_motion());
                } else {
                    (h_left.prev_page)();
                }
            });

            let list_right = scroll_list_ref;
            let h_right = h_keys.clone();
            on_key_with("right", repeat_opts, move |_| {
                if h_right.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_right.scroll_to(point(px(0.0), px(next)), !is_reduced_motion());
                } else {
                    (h_right.next_page)();
                }
            });

            let list_up = scroll_list_ref;
            let h_up = h_keys.clone();
            on_key_with("up", repeat_opts, move |_| {
                if h_up.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = (scroll_offset_y.get() - step).max(0.0);
                    scroll_offset_y.replace(next);
                    list_up.scroll_to(point(px(0.0), px(next)), !is_reduced_motion());
                } else {
                    (h_up.prev_page)();
                }
            });

            let list_down = scroll_list_ref;
            let h_down = h_keys.clone();
            on_key_with("down", repeat_opts, move |_| {
                if h_down.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_down.scroll_to(point(px(0.0), px(next)), !is_reduced_motion());
                } else {
                    (h_down.next_page)();
                }
            });

            let list_space = scroll_list_ref;
            let h_space = h_keys.clone();
            on_key_with("space", repeat_opts, move |_| {
                if h_space.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.85).max(320.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_space.scroll_to(point(px(0.0), px(next)), !is_reduced_motion());
                } else {
                    (h_space.next_page)();
                }
            });

            on_key_with("=", repeat_opts, move |_| {
                zoom.set(clamp_zoom(zoom.get_untracked() + 0.25));
            });
            on_key_with("shift+=", repeat_opts, move |_| {
                zoom.set(clamp_zoom(zoom.get_untracked() + 0.25));
            });
            on_key_with("-", repeat_opts, move |_| {
                let next = clamp_zoom(zoom.get_untracked() - 0.25);
                zoom.set(next);
                if next <= 1.0 {
                    pan.set((0.0, 0.0));
                }
            });
            on_key("0", move |_| {
                zoom.set(1.0);
                pan.set((0.0, 0.0));
            });
        });
    }

    let list_for_scroll = scroll_list_ref;
    let list_for_pill = scroll_list_ref;
    let at_top_wheel = Rc::clone(&at_top);
    let at_top_scroll = Rc::clone(&at_top);
    let at_bottom_wheel = Rc::clone(&at_bottom);
    let at_bottom_scroll = Rc::clone(&at_bottom);
    let pull_wheel = raw_pull_y;
    let pull_scroll = raw_pull_y;

    let h_wheel = host.clone();
    let h_load = host.clone();
    let h_load_hud = host.clone();
    let h_body = host.clone();
    let h_top_vis = host.clone();
    let h_top = host.clone();
    let h_bot_vis = host.clone();
    let h_bot = host.clone();
    let h_sb_act = host.clone();
    let h_sb_vis = host.clone();
    let h_sb_txt = host.clone();
    let h_aux_back = host;

    let canvas = view()
        .test_id("reader-canvas")
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(move || reader_color("reader-canvas"))
        .on_layout(move |bounds: &Bounds<Points>| {
            let insets = reader_safe_insets();
            let w = (bounds.size.width.0 - insets.left - insets.right).max(200.0);
            let h = (bounds.size.height.0 - insets.top - insets.bottom).max(200.0);
            let cur = viewport.get_untracked();
            if (cur.0 - w).abs() > 0.5 || (cur.1 - h).abs() > 0.5 {
                viewport.set((w, h));
            }
        })
        .on_wheel(move |e: &WheelEvent| {
            let (dx, dy) = e.delta.xy();
            if e.modifiers.ctrl {
                if dy.abs() <= 0.001 {
                    return;
                }
                let delta = if dy < 0.0 { 0.15 } else { -0.15 };
                let next = clamp_zoom(zoom.get_untracked() + delta);
                zoom.set(next);
                if next <= 1.0 {
                    pan.set((0.0, 0.0));
                }
                return;
            }
            if !h_wheel.is_scroll() {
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
                        (h_wheel.next_page)();
                    } else {
                        (h_wheel.prev_page)();
                    }
                }
            } else if at_bottom_wheel.get()
                && dy > 0.0
                && untracked(|| (h_wheel.has_next_chapter)())
            {
                let now = Instant::now();
                let expired = last_wheel_overscroll
                    .get()
                    .is_none_or(|prev| now.duration_since(prev) > Duration::from_millis(650));
                let prev_acc = if expired || wheel_overscroll.get() < 0.0 {
                    0.0
                } else {
                    wheel_overscroll.get()
                };
                let acc = prev_acc + dy.min(90.0);
                last_wheel_overscroll.set(Some(now));
                wheel_overscroll.set(acc);
                wheel_prev_ready.set(false);
                if !is_reduced_motion() {
                    pull_wheel.set(-(acc * 1.1).min(240.0));
                }
                wheel_overscroll_ready.set(acc >= 140.0);
                let reset_seq = wheel_reset_gen.get().wrapping_add(1);
                wheel_reset_gen.set(reset_seq);
                if acc >= 220.0 {
                    wheel_overscroll.set(0.0);
                    wheel_overscroll_ready.set(false);
                    if is_reduced_motion() {
                        pull_wheel.set(0.0);
                    } else {
                        pull_wheel.spring(0.0, drag_release_spring());
                    }
                    let hn = h_wheel.clone();
                    spawn(async move {
                        (hn.next_chapter)();
                    });
                } else {
                    let gen_rc = Rc::clone(&wheel_reset_gen);
                    let acc_rc = Rc::clone(&wheel_overscroll);
                    let pw = pull_wheel;
                    spawn(async move {
                        timer(Duration::from_millis(320)).await;
                        if gen_rc.get() == reset_seq {
                            acc_rc.set(0.0);
                            wheel_prev_ready.set(false);
                            wheel_overscroll_ready.set(false);
                            if is_reduced_motion() {
                                pw.set(0.0);
                            } else {
                                pw.spring(0.0, drag_release_spring());
                            }
                        }
                    });
                }
            } else if at_top_wheel.get() && dy < 0.0 && untracked(|| (h_wheel.has_prev_chapter)()) {
                let now = Instant::now();
                let expired = last_wheel_overscroll
                    .get()
                    .is_none_or(|prev| now.duration_since(prev) > Duration::from_millis(650));
                let prev_mag = if expired || wheel_overscroll.get() > 0.0 {
                    0.0
                } else {
                    -wheel_overscroll.get()
                };
                let mag = prev_mag + (-dy).min(90.0);
                last_wheel_overscroll.set(Some(now));
                wheel_overscroll.set(-mag);
                wheel_overscroll_ready.set(false);
                if !is_reduced_motion() {
                    pull_wheel.set((mag * 1.1).min(240.0));
                }
                wheel_prev_ready.set(mag >= 140.0);
                let reset_seq = wheel_reset_gen.get().wrapping_add(1);
                wheel_reset_gen.set(reset_seq);
                if mag >= 220.0 {
                    wheel_overscroll.set(0.0);
                    wheel_prev_ready.set(false);
                    if is_reduced_motion() {
                        pull_wheel.set(0.0);
                    } else {
                        pull_wheel.spring(0.0, drag_release_spring());
                    }
                    let hp = h_wheel.clone();
                    spawn(async move {
                        hp.go_prev_chapter_at_end();
                    });
                } else {
                    let gen_rc = Rc::clone(&wheel_reset_gen);
                    let acc_rc = Rc::clone(&wheel_overscroll);
                    let pw = pull_wheel;
                    spawn(async move {
                        timer(Duration::from_millis(320)).await;
                        if gen_rc.get() == reset_seq {
                            acc_rc.set(0.0);
                            wheel_prev_ready.set(false);
                            wheel_overscroll_ready.set(false);
                            if is_reduced_motion() {
                                pw.set(0.0);
                            } else {
                                pw.spring(0.0, drag_release_spring());
                            }
                        }
                    });
                }
            } else if (dy < 0.0 && wheel_overscroll.get() > 0.0)
                || (dy > 0.0 && wheel_overscroll.get() < 0.0)
            {
                wheel_overscroll.set(0.0);
                wheel_prev_ready.set(false);
                wheel_overscroll_ready.set(false);
                if is_reduced_motion() {
                    pull_wheel.set(0.0);
                } else {
                    pull_wheel.spring(0.0, drag_release_spring());
                }
            }
        })
        .child(
            view()
                .test_id("reader-manga-body")
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .pt(move || px(reader_safe_insets().top))
                .pb(move || px(reader_safe_insets().bottom))
                .pl(move || px(reader_safe_insets().left))
                .pr(move || px(reader_safe_insets().right))
                .child(
                    when(
                        move || (h_load.loading)(),
                        move || {
                            let hh = h_load_hud.clone();
                            view()
                                .flex_1()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .on_press(move || (hh.toggle_hud)())
                                .child(
                                    view()
                                        .size(px(28.0))
                                        .items_center()
                                        .justify_center()
                                        .style_when(
                                            move || !is_reduced_motion() && !prefetch_paused.get(),
                                            |s| s.animate_spin(),
                                        )
                                        .child(reader_svg_icon(icons::REFRESH, 22.0, move || {
                                            reader_color("reader-overlay-muted")
                                        })),
                                )
                                .child(
                                    text(move || tr("ReaderLoading"))
                                        .text_xs()
                                        .text_color(move || reader_color("reader-overlay-muted")),
                                )
                        },
                    )
                    .otherwise(move || {
                        let h_err_chk = h_body.clone();
                        let h_err_body = h_body.clone();
                        let h_err_hud = h_body.clone();
                        let h_empty_hud = h_body.clone();
                        let h_mode = h_body.clone();
                        let list_ref = list_for_scroll;
                        let at_top_outer = Rc::clone(&at_top_scroll);
                        let at_bot_outer = Rc::clone(&at_bottom_scroll);
                        let pull_outer = pull_scroll;
                        let prio_outer = prioritize_visible.clone();
                        when(
                            move || h_err_chk.error.as_ref().is_some_and(|f| f().is_some()),
                            move || {
                                let hh = h_err_hud.clone();
                                let he = h_err_body.clone();
                                view()
                                    .test_id("reader-manga-error")
                                    .flex_1()
                                    .items_center()
                                    .justify_center()
                                    .p_6()
                                    .gap_3()
                                    .on_press(move || (hh.toggle_hud)())
                                    .child(reader_svg_icon(icons::ALERT_CIRCLE, 32.0, move || {
                                        reader_dark(theme().destructive)
                                    }))
                                    .child(
                                        text(move || {
                                            he.error.as_ref().and_then(|f| f()).unwrap_or_default()
                                        })
                                        .text_sm()
                                        .text_center()
                                        .text_color(move || reader_dark(theme().destructive)),
                                    )
                            },
                        )
                        .otherwise(move || {
                            let h_empty_hud = h_empty_hud.clone();
                            let h_mode = h_mode.clone();
                            let list_ref = list_ref;
                            let at_top_outer = Rc::clone(&at_top_outer);
                            let at_bot_outer = Rc::clone(&at_bot_outer);
                            let pull_outer = pull_outer;
                            let prio_outer = prio_outer.clone();
                            when(
                                move || image_count_memo.get() == 0,
                                move || {
                                    let hh = h_empty_hud.clone();
                                    view()
                                        .flex_1()
                                        .items_center()
                                        .justify_center()
                                        .gap_3()
                                        .on_press(move || (hh.toggle_hud)())
                                        .child(reader_svg_icon(icons::IMAGE, 32.0, move || {
                                            reader_color("reader-overlay-muted")
                                        }))
                                        .child(
                                            text(move || tr("ReaderNoImages"))
                                                .text_sm()
                                                .text_color(move || {
                                                    reader_color("reader-overlay-foreground")
                                                }),
                                        )
                                },
                            )
                            .otherwise(move || {
                                let h_sc = h_mode.clone();
                                let h_pf = h_mode.clone();
                                let h_is_sc = h_mode.clone();
                                let list_ref = list_ref;
                                let at_top_sc = Rc::clone(&at_top_outer);
                                let at_bot_sc = Rc::clone(&at_bot_outer);
                                let pull_sc = pull_outer;
                                let prio_sc = prio_outer.clone();
                                let prio_pf = prio_outer.clone();
                                when(
                                    move || h_is_sc.is_scroll(),
                                    move || {
                                        let h_ch_key = h_sc.clone();
                                        let h_sc_inner = h_sc.clone();
                                        let list_inner = list_ref;
                                        let at_top_inner = Rc::clone(&at_top_sc);
                                        let at_bot_inner = Rc::clone(&at_bot_sc);
                                        let pull_inner = pull_sc;
                                        let prio_inner = prio_sc.clone();
                                        // Key scroll_reader_view per chapter so NSH mounts a fresh List
                                        // instead of reconciling in place with the previous chapter's scroll offset.
                                        dynamic(move || {
                                            let ch_idx = (h_ch_key.chapter_index)();
                                            view()
                                                .key(format!("manga-scroll-ch-{ch_idx}"))
                                                .flex_1()
                                                .w_full()
                                                .h_full()
                                                .child(scroll_reader_view(
                                                    h_sc_inner.clone(),
                                                    images_memo,
                                                    image_count_memo,
                                                    viewport,
                                                    zoom,
                                                    list_inner,
                                                    scroll_offset_y,
                                                    Rc::clone(&at_top_inner),
                                                    Rc::clone(&at_bot_inner),
                                                    pull_inner,
                                                    wheel_prev_ready,
                                                    wheel_overscroll_ready,
                                                    prefetch_paused,
                                                    prio_inner.clone(),
                                                ))
                                                .into_element()
                                        })
                                    },
                                )
                                .otherwise(move || {
                                    pageflip_reader_view(
                                        h_pf.clone(),
                                        images_memo,
                                        image_count_memo,
                                        viewport,
                                        zoom,
                                        pan,
                                        prefetch_paused,
                                        prio_pf.clone(),
                                    )
                                })
                            })
                        })
                    }),
                ),
        )
        .child(when(
            move || (h_top_vis.hud_visible)(),
            move || hud_top_bar(win.clone(), h_top.clone(), chapter_count_memo, zoom, pan),
        ))
        .child(when(
            move || (h_bot_vis.hud_visible)(),
            move || {
                hud_bottom_pill(
                    h_bot.clone(),
                    image_count_memo,
                    page_jump_open,
                    page_jump_draft,
                    list_for_pill,
                )
            },
        ))
        .child(reader_status_bar(
            Rc::new(move || (h_sb_act.is_active)()),
            Rc::new(move || (h_sb_vis.show_status_bar)() && !(h_sb_vis.hud_visible)()),
            Rc::new(move || {
                let total = image_count_memo.get();
                let cur = if total == 0 {
                    0
                } else {
                    ((h_sb_txt.page)() + 1).min(total)
                };
                let ch = (h_sb_txt.current_chapter_name)();
                if ch.is_empty() {
                    format!("{cur} / {total}")
                } else {
                    format!("{ch}  ·  {cur} / {total}")
                }
            }),
            Rc::new(|| reader_color("reader-overlay-muted")),
        ));

    bind_aux_navigation(canvas, move || (h_aux_back.go_back)(), || {})
}
