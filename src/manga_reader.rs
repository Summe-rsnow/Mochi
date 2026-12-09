//! Immersive distraction-free comic/manga reader (`Scroll` & `PageFlip` modes,
//! single/double spread with RTL support, zoom & drag pan, floating HUD,
//! Chapter Picker, Quick Settings & Page Jump popovers, and scoped keyboard shortcuts).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{icons, radius, MOTION_FAST_MS, MOTION_INSTANT_MS};
use nsh_base::{button, input, theme, PopoverEvent};
use nsh_core::element::desktop::{title_bar, WindowRef};
use nsh_core::element::{ImageSrc, StyleRefinement};
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_core::PanActivation;

use crate::hud::{
    reader_chapter_picker, reader_color, reader_dark, reader_focus_ring, reader_hint_tooltip,
    reader_icon_button, reader_icon_button_reactive_icon, reader_segmented_group,
    reader_segmented_item, reader_status_bar, reader_styled_popover, reader_svg_icon,
    reader_toggle_switch, reader_window_controls,
};
use crate::i18n::tr;
use crate::models::{FitMode, PageLayout, ReaderChapterInfo, ReadingMode};

/// Host adapter connecting a local (`Mango`) or online (`Matcha`) store to [`manga_reader_screen`].
#[derive(Clone)]
pub struct MangaReaderHost {
    pub is_active: Rc<dyn Fn() -> bool>,
    pub loading: Rc<dyn Fn() -> bool>,
    pub images: Rc<dyn Fn() -> Vec<String>>,
    pub image_src: Rc<dyn Fn(usize) -> Option<ImageSrc>>,
    pub request_image: Rc<dyn Fn(&str)>,
    pub page: Rc<dyn Fn() -> usize>,
    pub set_page: Rc<dyn Fn(usize)>,
    pub prev_page: Rc<dyn Fn()>,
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
    pub prev_chapter: Rc<dyn Fn()>,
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
    fn image_count(&self) -> usize {
        (self.images)().len()
    }

    fn is_scroll(&self) -> bool {
        (self.mode)() == ReadingMode::Scroll
    }

    fn is_double(&self) -> bool {
        (self.mode)() == ReadingMode::PageFlip && (self.layout)() == PageLayout::Double
    }

    fn page_image_src_or_request(&self, index: usize) -> ImageSrc {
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

fn clamp_zoom(z: f32) -> f32 {
    z.clamp(0.5, 3.0)
}

fn fit_width_for_scroll(fit: FitMode, vw: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Width => px((vw * zoom).max(160.0)).into(),
        FitMode::Best => px((vw.min(980.0) * zoom).max(160.0)).into(),
        FitMode::Height | FitMode::Actual => Length::Auto,
    }
}

fn fit_height_for_scroll(fit: FitMode, vh: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Height => px((vh * zoom).max(160.0)).into(),
        FitMode::Width | FitMode::Best | FitMode::Actual => Length::Auto,
    }
}

fn fit_max_width_for_scroll(fit: FitMode, vw: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Height => px((vw * zoom).max(160.0)).into(),
        FitMode::Width | FitMode::Best | FitMode::Actual => Length::Auto,
    }
}

fn reader_safe_insets() -> bento::shell::SafeInsets {
    bento::shell::effective_safe_insets()
}

#[allow(clippy::too_many_arguments)]
fn scroll_reader_view(
    host: MangaReaderHost,
    viewport: Signal<(f32, f32)>,
    zoom: Signal<f32>,
    scroll_list_ref: ElementRef,
    scroll_offset_y: Stored<f32>,
    at_top: Rc<Cell<bool>>,
    at_bottom: Rc<Cell<bool>>,
    raw_pull_y: AnimatedValue,
    wheel_prev_ready: Signal<bool>,
    wheel_overscroll_ready: Signal<bool>,
) -> impl IntoElement {
    let initial_idx = untracked(|| {
        let cnt = host.image_count();
        if cnt == 0 {
            0
        } else {
            (host.page)().min(cnt - 1)
        }
    });
    let mounted_at = Instant::now();
    scroll_offset_y.replace(0.0);
    at_top.set(initial_idx == 0);
    at_bottom.set(false);
    raw_pull_y.set(0.0);

    let h_count = host.clone();
    let h_item = host.clone();
    let h_keys = host.clone();
    let h_view = host.clone();
    let h_scroll = host.clone();
    let h_hd_has = host.clone();
    let h_hd_prev = host.clone();
    let h_ft_has = host.clone();
    let h_ft_next = host.clone();
    let h_pan_en = host.clone();
    let h_pan_next = host;

    let image_count_memo = computed(move || h_count.image_count());
    let last_viewable_at: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let last_viewable_scroll = last_viewable_at.clone();
    let at_top_scroll = Rc::clone(&at_top);
    let at_bottom_scroll = Rc::clone(&at_bottom);

    // Progressive bidirectional rubber-band damping evaluated natively on the UI/compositor thread
    let damped_pull_y = raw_pull_y.interpolate(
        &[-320.0, -180.0, -90.0, 0.0, 90.0, 180.0, 320.0],
        &[-84.0, -62.0, -38.0, 0.0, 38.0, 62.0, 84.0],
    );

    let header_el = when(
        move || (h_hd_has.has_prev_chapter)(),
        move || {
            let h_hd_go = h_hd_prev.clone();
            let is_mobile = bento::shell::is_mobile_platform();
            view()
                .w_full()
                .min_h(px(72.0))
                .px_4()
                .py_3p5()
                .items_center()
                .justify_center()
                .gap_1p5()
                .child(
                    button()
                        .test_id("reader-scroll-prev-chapter-btn")
                        .on_press(move || {
                            let h = h_hd_go.clone();
                            spawn(async move {
                                (h.prev_chapter)();
                            });
                        })
                        .accessibility_label(move || Some(tr("ReaderPrevChapter")))
                        .h(px(36.0))
                        .px_4()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .rounded_full()
                        .border_1()
                        .border_color(move || {
                            if wheel_prev_ready.get() {
                                reader_dark(theme().primary)
                            } else {
                                reader_color("reader-overlay-border")
                            }
                        })
                        .bg(move || reader_color("reader-overlay"))
                        .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
                        .active(|s| {
                            s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 })
                        })
                        .focus_visible(reader_focus_ring)
                        .child(reader_svg_icon(icons::CHEVRONS_LEFT, 14.0, move || {
                            if wheel_prev_ready.get() {
                                reader_dark(theme().primary)
                            } else {
                                reader_color("reader-overlay-muted")
                            }
                        }))
                        .child(
                            text(move || {
                                if wheel_prev_ready.get() {
                                    tr("ReaderReleasePrevChapter")
                                } else if is_mobile {
                                    tr("ReaderPullPrevChapter")
                                } else {
                                    tr("ReaderPrevChapter")
                                }
                            })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if wheel_prev_ready.get() {
                                    reader_dark(theme().primary)
                                } else {
                                    reader_color("reader-overlay-foreground")
                                }
                            }),
                        ),
                )
                .child(when(
                    move || !is_mobile,
                    || {
                        text(move || tr("ReaderWheelPrevChapter"))
                            .text_xs()
                            .text_color(move || reader_color("reader-overlay-muted"))
                    },
                ))
        },
    );

    let footer_el = view()
        .w_full()
        .min_h(px(76.0))
        .px_4()
        .py_4()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            when(
                move || (h_ft_has.has_next_chapter)(),
                move || {
                    let h_ft_go = h_ft_next.clone();
                    let is_mobile = bento::shell::is_mobile_platform();
                    view()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .child(
                            button()
                                .test_id("reader-scroll-next-chapter-btn")
                                .on_press(move || {
                                    let h = h_ft_go.clone();
                                    spawn(async move {
                                        (h.next_chapter)();
                                    });
                                })
                                .accessibility_label(move || Some(tr("ReaderNextChapter")))
                                .h(px(36.0))
                                .px_4()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .rounded_full()
                                .border_1()
                                .border_color(move || {
                                    if wheel_overscroll_ready.get() {
                                        reader_dark(theme().primary)
                                    } else {
                                        reader_color("reader-overlay-border")
                                    }
                                })
                                .bg(move || reader_color("reader-overlay"))
                                .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
                                .active(|s| {
                                    s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 })
                                })
                                .focus_visible(reader_focus_ring)
                                .child(
                                    text(move || {
                                        if wheel_overscroll_ready.get() {
                                            tr("ReaderReleaseNextChapter")
                                        } else if is_mobile {
                                            tr("ReaderPullNextChapter")
                                        } else {
                                            tr("ReaderNextChapter")
                                        }
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || {
                                        if wheel_overscroll_ready.get() {
                                            reader_dark(theme().primary)
                                        } else {
                                            reader_color("reader-overlay-foreground")
                                        }
                                    }),
                                )
                                .child(reader_svg_icon(icons::CHEVRONS_RIGHT, 14.0, move || {
                                    if wheel_overscroll_ready.get() {
                                        reader_dark(theme().primary)
                                    } else {
                                        reader_color("reader-overlay-muted")
                                    }
                                })),
                        )
                        .child(when(
                            move || !is_mobile,
                            || {
                                text(move || tr("ReaderWheelNextChapter"))
                                    .text_xs()
                                    .text_color(move || reader_color("reader-overlay-muted"))
                            },
                        ))
                },
            )
            .otherwise(|| {
                text(move || tr("ReaderEnd"))
                    .text_xs()
                    .text_color(move || reader_color("reader-overlay-muted"))
            }),
        );

    let list_el = virtual_list(
        move || image_count_memo.get(),
        move |at| {
            let h_loaded = h_item.clone();
            let h_hud = h_item.clone();
            let h_gap = h_item.clone();
            let h_img = h_item.clone();
            let h_fit1 = h_item.clone();
            let h_fit2 = h_item.clone();
            let h_fit3 = h_item.clone();
            let h_fit4 = h_item.clone();

            let idx_loaded = move || (h_loaded.image_src)(at.index()).is_some();
            let idx_loaded2 = idx_loaded.clone();
            view()
                .w_full()
                .items_center()
                .justify_center()
                .py(move || {
                    if (h_gap.scroll_gap)() {
                        px(4.0)
                    } else {
                        px(0.0)
                    }
                })
                .on_press(move || (h_hud.toggle_hud)())
                .child(
                    view()
                        .relative()
                        .items_center()
                        .justify_center()
                        .min_h(move || {
                            if idx_loaded() {
                                Length::Auto
                            } else {
                                px(420.0).into()
                            }
                        })
                        .child(when(
                            move || !idx_loaded2(),
                            || {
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
                                    }))
                            },
                        ))
                        .child(
                            image(move || h_img.page_image_src_or_request(at.index()))
                                .object_fit(move || match (h_fit1.fit_mode)() {
                                    FitMode::Actual => ResizeMode::Center,
                                    _ => ResizeMode::Contain,
                                })
                                .w(move || {
                                    fit_width_for_scroll(
                                        (h_fit2.fit_mode)(),
                                        viewport.get().0,
                                        zoom.get(),
                                    )
                                })
                                .h(move || {
                                    fit_height_for_scroll(
                                        (h_fit3.fit_mode)(),
                                        viewport.get().1,
                                        zoom.get(),
                                    )
                                })
                                .max_w(move || {
                                    fit_max_width_for_scroll(
                                        (h_fit4.fit_mode)(),
                                        viewport.get().0,
                                        zoom.get(),
                                    )
                                }),
                        ),
                )
        },
    )
    .keys(move || (h_keys.images)())
    .estimated_item_size(px(720.0))
    .initial_scroll_index(initial_idx)
    .header(header_el)
    .footer(footer_el)
    .viewability(Viewability {
        view_area_coverage_threshold: Some(percentage(0.15)),
        item_visible_threshold: None,
    })
    .on_viewable_items_change(move |items: &ViewableItems| {
        if let Some((first, last)) = items.viewable {
            // Guard initial mount measurement right after switching chapters so page 1 isn't clobbered
            if initial_idx == 0
                && first > 0
                && scroll_offset_y.get() <= 2.0
                && mounted_at.elapsed() < Duration::from_millis(180)
            {
                return;
            }
            last_viewable_at.set(Some(Instant::now()));
            (h_view.set_page)(first);
            untracked(|| {
                let imgs = (h_view.images)();
                let end = (last + 4).min(imgs.len().saturating_sub(1));
                for path in imgs.iter().take(end + 1).skip(first) {
                    (h_view.request_image)(path);
                }
            });
        }
    })
    .on_scroll(move |e: &ScrollEvent| {
        scroll_offset_y.replace(e.offset.y.0);
        let total = image_count_memo.get_untracked();
        if total == 0 {
            at_top_scroll.set(false);
            at_bottom_scroll.set(false);
            return;
        }
        let max_scroll = (e.content_size.height.0 - e.size.height.0).max(0.0);
        let y = e.offset.y.0;
        let near_top = y <= 8.0;
        let near_bottom = max_scroll <= 2.0 || y >= max_scroll - 8.0;
        at_top_scroll.set(near_top);
        at_bottom_scroll.set(near_bottom);
        if max_scroll <= 1.0 {
            return;
        }
        if initial_idx == 0 && y <= 2.0 && mounted_at.elapsed() < Duration::from_millis(180) {
            return;
        }
        let estimated = if y <= 2.0 {
            Some(0usize)
        } else if y >= max_scroll - 2.0 {
            Some(total.saturating_sub(1))
        } else if last_viewable_scroll.get().is_none() {
            let ratio = (y / max_scroll).clamp(0.0, 1.0);
            Some(((ratio * total.saturating_sub(1) as f32).round() as usize).min(total - 1))
        } else {
            None
        };
        if let Some(target) = estimated
            && untracked(|| (h_scroll.page)()) != target
        {
            (h_scroll.set_page)(target);
            untracked(|| {
                let imgs = (h_scroll.images)();
                let end = (target + 4).min(imgs.len().saturating_sub(1));
                for path in imgs.iter().take(end + 1).skip(target) {
                    (h_scroll.request_image)(path);
                }
            });
        }
    })
    .element_ref(&scroll_list_ref)
    .flex_1()
    .w_full();

    let pull_end = raw_pull_y.clone();
    let inner_wrap = view().flex_1().w_full().h_full().child(list_el);
    let inner_wrap = if reduce_motion() {
        inner_wrap
    } else {
        inner_wrap.bind_translate_y(&damped_pull_y)
    };

    view()
        .flex_1()
        .w_full()
        .h_full()
        .overflow_hidden()
        .pan_enabled(move || (h_pan_en.has_next_chapter)() || (h_pan_en.has_prev_chapter)())
        .pan_activation(PanActivation::vertical(px(8.0), px(24.0)))
        .pan_values(None, Some(&raw_pull_y))
        .on_pan_end(move |e: &PanEvent| {
            if reduce_motion() {
                pull_end.set(0.0);
            } else {
                pull_end.spring(0.0, Spring::new(260.0).damping_ratio(0.88));
            }
            if !e.cancelled {
                if (e.translation.y.0 <= -68.0 || e.velocity_y <= -380.0)
                    && untracked(|| (h_pan_next.has_next_chapter)())
                {
                    let hn = h_pan_next.clone();
                    spawn(async move {
                        (hn.next_chapter)();
                    });
                } else if (e.translation.y.0 >= 68.0 || e.velocity_y >= 380.0)
                    && untracked(|| (h_pan_next.has_prev_chapter)())
                {
                    let hp = h_pan_next.clone();
                    spawn(async move {
                        (hp.prev_chapter)();
                    });
                }
            }
        })
        .child(inner_wrap)
}

fn single_page_view(
    host: MangaReaderHost,
    viewport: Signal<(f32, f32)>,
    index_fn: impl Fn() -> usize + Clone + 'static,
) -> impl IntoElement {
    let h_img = host.clone();
    let h_fit1 = host.clone();
    let h_fit2 = host.clone();
    let h_fit3 = host;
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
        })
}

fn spread_slot_view(
    host: MangaReaderHost,
    viewport: Signal<(f32, f32)>,
    index_fn: impl Fn() -> usize + Clone + 'static,
) -> impl IntoElement {
    let h_cnt = host.clone();
    let idx_chk = index_fn.clone();
    view()
        .flex_1()
        .h_full()
        .items_center()
        .justify_center()
        .child(when(
            move || idx_chk() < h_cnt.image_count(),
            move || {
                let h_img = host.clone();
                let h_fit1 = host.clone();
                let h_fit2 = host.clone();
                let h_fit3 = host.clone();
                let idx_img = index_fn.clone();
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
                    })
            },
        ))
}

fn pageflip_reader_view(
    host: MangaReaderHost,
    viewport: Signal<(f32, f32)>,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
) -> impl IntoElement {
    let drag_last: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let swipe_start: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let swipe_last: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let drag_moved: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let last_swipe_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));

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
    let h_prev = host.clone();
    let h_hud = host.clone();
    let h_next = host;

    view()
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .claim_touches(TouchClaim::on_move().capture().ask(move |req: &ClaimRequest| {
            let dx = req.event.gesture.delta.x.0.abs();
            let dy = req.event.gesture.delta.y.0.abs();
            if zoom.get_untracked() > 1.0 {
                if dx > 6.0 || dy > 6.0 {
                    req.claim();
                }
            } else if dx > 10.0 && dx > dy * 1.1 {
                req.claim();
            }
        }))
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
            }
        })
        .on_responder_release(move |e: &ResponderEvent| {
            dl_touch_end.set(None);
            ss_touch_end.set(None);
            sl_touch_end.set(None);
            dm_touch_end.set(true);
            if zoom.get_untracked() <= 1.0 {
                let dx = e.gesture.delta.x.0;
                let dy = e.gesture.delta.y.0;
                let vx = e.gesture.vx;
                if (dx.abs() >= 36.0 || vx.abs() >= 350.0) && dx.abs() > dy.abs() * 1.1 {
                    let now = Instant::now();
                    let allow = st_touch_end
                        .get()
                        .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(180));
                    if allow {
                        st_touch_end.set(Some(now));
                        let go_next = if dx.abs() >= 36.0 { dx < 0.0 } else { vx < 0.0 };
                        let h_defer = h_touch_end.clone();
                        // Defer page/chapter switch out of on_responder_release so the
                        // touch responder finishes releasing cleanly before loading unmounts this view.
                        spawn(async move {
                            if go_next {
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
                    if dx < 0.0 {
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
                    if dx < 0.0 {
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
                                .child(spread_slot_view(h_spread.clone(), viewport, left_idx))
                                .child(spread_slot_view(h_spread.clone(), viewport, right_idx))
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
                        .on_press(move || {
                            if !dm_left.replace(false) {
                                let h = h_prev.clone();
                                spawn(async move { (h.prev_page)() });
                            }
                        }),
                )
                .child(
                    view()
                        .w(relative(0.50))
                        .h_full()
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
                        .on_press(move || {
                            if !dm_right.replace(false) {
                                let h = h_next.clone();
                                spawn(async move { (h.next_page)() });
                            }
                        }),
                ),
        )
}

fn chapter_picker_popover(host: MangaReaderHost) -> impl IntoElement {
    let h_go = host.clone();
    reader_chapter_picker(
        host.chapters,
        host.chapter_index,
        host.current_chapter_name,
        host.chapter_picker_open,
        host.set_chapter_picker_open,
        Rc::new(move |idx, _| (h_go.go_to_chapter)(idx)),
    )
}

fn quick_settings_row(label_key: &'static str, control: impl IntoElement) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(move || tr(label_key))
                .text_xs()
                .text_color(move || reader_color("reader-overlay-muted")),
        )
        .child(control)
}

fn quick_settings_popover(
    host: MangaReaderHost,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
) -> impl IntoElement {
    let trigger_sz = if bento::shell::is_mobile_platform() { 44.0 } else { 32.0 };
    let trigger = button()
        .accessibility_label(move || Some(tr("ReaderSettings")))
        .w(px(trigger_sz))
        .h(px(trigger_sz))
        .items_center()
        .justify_center()
        .rounded(radius)
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
        .focus_visible(reader_focus_ring)
        .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
        .child(reader_svg_icon(icons::SLIDERS, 16.0, move || {
            reader_color("reader-overlay-foreground")
        }));

    let h_open = host.clone();
    let h_open_ch = host.clone();
    let h_m1 = host.clone();
    let h_m2 = host.clone();
    let h_m3 = host.clone();
    let h_m4 = host.clone();
    let h_m_pf = host.clone();
    let h_m_sc = host.clone();
    let h_l = host.clone();
    let h_gap_c = host.clone();
    let h_gap_s = host.clone();
    let h_rtl_c = host.clone();
    let h_rtl_s = host.clone();
    let h_sb_c = host.clone();
    let h_sb_s = host.clone();

    let fit_item = |mode: FitMode, key: &'static str| {
        let hc = host.clone();
        let hs = host.clone();
        reader_segmented_item(
            move || (hc.fit_mode)() == mode,
            move || tr(key),
            move || (hs.set_fit_mode)(mode),
        )
    };

    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(reader_hint_tooltip(move || tr("ReaderSettings")))
        .child(
            reader_styled_popover()
                .open(move || Some((h_open.quick_settings_open)()))
                .on_open_change(move |e: &PopoverEvent| {
                    if let PopoverEvent::OpenChange(open, _) = e {
                        (h_open_ch.set_quick_settings_open)(*open);
                    }
                })
                .placement(Placement::Bottom)
                .align(Align::End)
                .popup_style(|s| {
                    s.w(px(312.0))
                        .p_3()
                        .rounded(radius)
                        .border_1()
                        .border_color(move || reader_color("reader-overlay-border"))
                        .bg(move || reader_color("reader-overlay"))
                        .text_color(move || reader_color("reader-overlay-foreground"))
                        .shadow_lg()
                        .transition_all()
                        .duration(move || if reduce_motion() { 0.0 } else { MOTION_INSTANT_MS })
                })
                .trigger(trigger)
                .child(
                    view()
                        .test_id("reader-quick-settings-popup")
                        .gap_3()
                        .child(
                            text(move || tr("ReaderSettings"))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || reader_color("reader-overlay-foreground")),
                        )
                        .child(quick_settings_row(
                            "SettingsReadingMode",
                            reader_segmented_group()
                                .child(reader_segmented_item(
                                    move || (h_m1.mode)() == ReadingMode::Scroll,
                                    move || tr("ReaderScroll"),
                                    move || (h_m2.set_mode)(ReadingMode::Scroll),
                                ))
                                .child(reader_segmented_item(
                                    move || (h_m3.mode)() == ReadingMode::PageFlip,
                                    move || tr("ReaderPageFlip"),
                                    move || (h_m4.set_mode)(ReadingMode::PageFlip),
                                )),
                        ))
                        .child(when(
                            move || (h_m_sc.mode)() == ReadingMode::Scroll,
                            move || {
                                let hc = h_gap_c.clone();
                                let hs = h_gap_s.clone();
                                quick_settings_row(
                                    "ReaderPageGap",
                                    reader_toggle_switch(
                                        move || (hc.scroll_gap)(),
                                        move || Some(tr("ReaderPageGap")),
                                        move |v| (hs.set_scroll_gap)(v),
                                    ),
                                )
                            },
                        ))
                        .child(when(
                            move || (h_m_pf.mode)() == ReadingMode::PageFlip,
                            move || {
                                let h1 = h_l.clone();
                                let h2 = h_l.clone();
                                let h3 = h_l.clone();
                                let h4 = h_l.clone();
                                quick_settings_row(
                                    "SettingsLayout",
                                    reader_segmented_group()
                                        .child(reader_segmented_item(
                                            move || (h1.layout)() == PageLayout::Single,
                                            move || tr("SettingsLayoutSingle"),
                                            move || (h2.set_layout)(PageLayout::Single),
                                        ))
                                        .child(reader_segmented_item(
                                            move || (h3.layout)() == PageLayout::Double,
                                            move || tr("SettingsLayoutDouble"),
                                            move || (h4.set_layout)(PageLayout::Double),
                                        )),
                                )
                            },
                        ))
                        .child(quick_settings_row(
                            "ReaderFit",
                            reader_segmented_group()
                                .child(fit_item(FitMode::Width, "FitModeWidth"))
                                .child(fit_item(FitMode::Height, "FitModeHeight"))
                                .child(fit_item(FitMode::Best, "FitModeBest"))
                                .child(fit_item(FitMode::Actual, "FitModeActual")),
                        ))
                        .child(quick_settings_row(
                            "ReaderRTL",
                            reader_toggle_switch(
                                move || (h_rtl_c.rtl)(),
                                move || Some(tr("ReaderRTL")),
                                move |v| (h_rtl_s.set_rtl)(v),
                            ),
                        ))
                        .child(quick_settings_row(
                            "ReaderStatusBar",
                            reader_toggle_switch(
                                move || (h_sb_c.show_status_bar)(),
                                move || Some(tr("ReaderStatusBar")),
                                move |v| (h_sb_s.set_show_status_bar)(v),
                            ),
                        ))
                        .child(quick_settings_row(
                            "ReaderResetZoom",
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(reader_icon_button(
                                    icons::ZOOM_OUT,
                                    move || Some(tr("ReaderZoomOut")),
                                    move || tr("ReaderZoomOut"),
                                    || false,
                                    move || {
                                        let next = clamp_zoom(zoom.get_untracked() - 0.25);
                                        zoom.set(next);
                                        if next <= 1.0 {
                                            pan.set((0.0, 0.0));
                                        }
                                    },
                                ))
                                .child(
                                    button()
                                        .on_press(move || {
                                            zoom.set(1.0);
                                            pan.set((0.0, 0.0));
                                        })
                                        .accessibility_label(move || Some(tr("ReaderResetZoom")))
                                        .h(px(28.0))
                                        .px_2p5()
                                        .items_center()
                                        .justify_center()
                                        .rounded(radius)
                                        .border_1()
                                        .border_color(move || {
                                            reader_color("reader-overlay-border")
                                        })
                                        .hover(|s| {
                                            s.bg(move || reader_color("reader-overlay-border"))
                                        })
                                        .transition_transform()
                                        .duration(move || {
                                            if reduce_motion() { 0.0 } else { MOTION_FAST_MS }
                                        })
                                        .active(|s| {
                                            s.scale(move || {
                                                if reduce_motion() { 1.0_f32 } else { 0.97_f32 }
                                            })
                                        })
                                        .focus_visible(reader_focus_ring)
                                        .child(
                                            text(move || {
                                                let pct = (zoom.get() * 100.0).round() as u32;
                                                format!("{pct}%")
                                            })
                                            .text_xs()
                                            .tabular_nums()
                                            .text_color(move || {
                                                reader_color("reader-overlay-foreground")
                                            }),
                                        ),
                                )
                                .child(reader_icon_button(
                                    icons::ZOOM_IN,
                                    move || Some(tr("ReaderZoomIn")),
                                    move || tr("ReaderZoomIn"),
                                    || false,
                                    move || {
                                        let next = clamp_zoom(zoom.get_untracked() + 0.25);
                                        zoom.set(next);
                                    },
                                )),
                        )),
                ),
        )
}

fn hud_top_bar(
    win: WindowRef,
    host: MangaReaderHost,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
) -> impl IntoElement {
    let win_back = win.clone();
    let win_fs = win.clone();
    let win_fs_icon = win.clone();
    let win_fs_label = win.clone();
    let win_fs_tip = win.clone();
    let win_ctrl_vis = win.clone();
    let win_ctrl = win;

    let h_back = host.clone();
    let h_prev_dis = host.clone();
    let h_prev = host.clone();
    let h_chs_len = host.clone();
    let h_picker = host.clone();
    let h_cur_name = host.clone();
    let h_next_dis = host.clone();
    let h_next = host.clone();
    let h_qs = host;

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
                    move || !(h_prev_dis.has_prev_chapter)(),
                    move || (h_prev.prev_chapter)(),
                ))
                .child(
                    when(
                        move || (h_chs_len.chapters)().len() > 1,
                        move || chapter_picker_popover(h_picker.clone()),
                    )
                    .otherwise(move || {
                        let hn = h_cur_name.clone();
                        view().px_2().child(
                            text(move || (hn.current_chapter_name)())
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
                    move || !(h_next_dis.has_next_chapter)(),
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
                .child(quick_settings_popover(h_qs, zoom, pan))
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
                    move || !is_window_fullscreen(&win_ctrl_vis),
                    move || reader_window_controls(win_ctrl.clone()),
                )),
        );

    if reduce_motion() {
        bar
    } else {
        let enter = motion().entering(MotionPreset::FadeInDown);
        bar.bind_motion(&enter)
    }
}

fn page_jump_popover(
    host: MangaReaderHost,
    page_jump_open: Signal<bool>,
    page_jump_draft: Signal<String>,
    scroll_list_ref: ElementRef,
) -> impl IntoElement {
    let list_submit = scroll_list_ref.clone();
    let list_confirm = scroll_list_ref;

    let h_dis = host.clone();
    let h_ind = host.clone();
    let h_jump = host.clone();
    let h_open_cnt = host.clone();
    let h_ph = host.clone();
    let h_tot = host;

    let trigger = button()
        .test_id("reader-page-indicator")
        .disabled(move || h_dis.image_count() == 0)
        .accessibility_label(move || Some(tr("ReaderJumpToPage")))
        .h(px(28.0))
        .px_2p5()
        .items_center()
        .justify_center()
        .rounded_full()
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
        .focus_visible(reader_focus_ring)
        .disabled_style(|s| s.opacity(0.45))
        .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
        .child(
            text(move || {
                let total = h_ind.image_count();
                if total == 0 {
                    return "0 / 0".to_owned();
                }
                let p = (h_ind.page)();
                if h_ind.is_double() && p + 1 < total {
                    format!("{}-{} / {total}", p + 1, p + 2)
                } else {
                    format!("{} / {total}", p + 1)
                }
            })
            .text_xs()
            .tabular_nums()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || reader_color("reader-overlay-foreground")),
        );

    let jump_with_draft = move |list: &ElementRef| {
        let draft = page_jump_draft.get_untracked();
        let total = untracked(|| h_jump.image_count());
        let parsed = draft.trim().parse::<usize>().ok();
        page_jump_open.set(false);
        if total == 0 {
            return;
        }
        let Some(one_based) = parsed else {
            return;
        };
        let mut target = one_based.saturating_sub(1).min(total - 1);
        if untracked(|| h_jump.is_double()) {
            target -= target % 2;
        }
        (h_jump.set_page)(target);
        if untracked(|| h_jump.is_scroll()) {
            list.scroll_to_index(
                target as u32,
                percentage(0.0),
                px(0.0),
                !reduce_motion(),
            );
        }
    };
    let jump_confirm = jump_with_draft.clone();

    view()
        .tooltip(reader_hint_tooltip(move || tr("ReaderJumpToPage")))
        .child(
            reader_styled_popover()
                .open(move || Some(page_jump_open.get()))
                .on_open_change(move |e: &PopoverEvent| {
                    if let PopoverEvent::OpenChange(open, _) = e {
                        if *open && untracked(|| h_open_cnt.image_count()) == 0 {
                            page_jump_open.set(false);
                        } else {
                            page_jump_open.set(*open);
                            if *open {
                                page_jump_draft.set(String::new());
                            }
                        }
                    }
                })
                .placement(Placement::Top)
                .align(Align::Center)
                .offset(px(8.0))
                .popup_style(|s| {
                    s.p_2()
                        .rounded(radius)
                        .border_1()
                        .border_color(move || reader_color("reader-overlay-border"))
                        .bg(move || reader_color("reader-overlay"))
                        .text_color(move || reader_color("reader-overlay-foreground"))
                        .shadow_lg()
                        .transition_all()
                        .duration(move || if reduce_motion() { 0.0 } else { MOTION_INSTANT_MS })
                })
                .trigger(trigger)
                .child(
                    view()
                        .test_id("reader-page-jump-popup")
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(move || tr("ReaderJumpPageLabel"))
                                .text_xs()
                                .text_color(move || reader_color("reader-overlay-muted")),
                        )
                        .child(
                            input()
                                .test_id("reader-page-jump-input")
                                .value(move || page_jump_draft.get())
                                .placeholder(move || {
                                    let total = h_ph.image_count();
                                    if total == 0 {
                                        "0".to_owned()
                                    } else {
                                        ((h_ph.page)() + 1).min(total).to_string()
                                    }
                                })
                                .label(move || tr("ReaderJumpPageLabel"))
                                .auto_focus(true)
                                .keyboard_type(KeyboardType::Number)
                                .keyboard_appearance(KeyboardAppearance::Dark)
                                .return_key_type(ReturnKeyType::Go)
                                .submit_behavior(SubmitBehavior::Submit)
                                .w(px(64.0))
                                .h(px(28.0))
                                .px_2()
                                .text_xs()
                                .tabular_nums()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(move || reader_dark(theme().input))
                                .bg(move || reader_dark(theme().background))
                                .text_color(move || reader_color("reader-overlay-foreground"))
                                .placeholder_color(move || {
                                    reader_color("reader-overlay-muted").dark
                                })
                                .caret_color(move || reader_dark(theme().primary).dark)
                                .selection_color(move || {
                                    reader_dark(theme().primary).dark.opacity(0.32)
                                })
                                .focus(|s: StyleRefinement| {
                                    s.border_color(move || reader_dark(theme().ring))
                                })
                                .on_change(move |raw: &str| {
                                    let digits: String =
                                        raw.chars().filter(|c| c.is_ascii_digit()).collect();
                                    page_jump_draft.set(digits);
                                })
                                .on_submit(move |_: &str| {
                                    jump_with_draft(&list_submit);
                                }),
                        )
                        .child(
                            text(move || format!("/ {}", h_tot.image_count()))
                                .text_xs()
                                .tabular_nums()
                                .text_color(move || reader_color("reader-overlay-muted")),
                        )
                        .child(
                            view()
                                .tooltip(reader_hint_tooltip(move || tr("ReaderJumpConfirm")))
                                .child(
                                    button()
                                        .test_id("reader-page-jump-confirm")
                                        .on_press(move || {
                                            jump_confirm(&list_confirm);
                                        })
                                        .accessibility_label(move || Some(tr("ReaderJumpConfirm")))
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(6.0))
                                        .bg(move || reader_dark(theme().primary))
                                        .hover(|s| s.opacity(0.9))
                                        .transition_transform()
                                        .duration(move || {
                                            if reduce_motion() { 0.0 } else { MOTION_FAST_MS }
                                        })
                                        .active(|s| {
                                            s.scale(move || {
                                                if reduce_motion() { 1.0_f32 } else { 0.95_f32 }
                                            })
                                        })
                                        .focus_visible(reader_focus_ring)
                                        .child(reader_svg_icon(icons::CHECK, 14.0, move || {
                                            reader_dark(theme().primary_foreground)
                                        })),
                                ),
                        ),
                ),
        )
}

fn hud_bottom_pill(
    host: MangaReaderHost,
    page_jump_open: Signal<bool>,
    page_jump_draft: Signal<String>,
    scroll_list_ref: ElementRef,
) -> impl IntoElement {
    let list_prev = scroll_list_ref.clone();
    let list_jump = scroll_list_ref.clone();
    let list_next = scroll_list_ref;

    let h_l_a11y = host.clone();
    let h_l_tip = host.clone();
    let h_l_dis = host.clone();
    let h_l_go = host.clone();
    let h_jump = host.clone();
    let h_r_a11y = host.clone();
    let h_r_tip = host.clone();
    let h_r_dis = host.clone();
    let h_r_go = host.clone();
    let h_save_dis = host.clone();
    let h_save_page = host.clone();
    let h_save_cb = host.save_image;

    let pill = view()
        .test_id("reader-hud-bottom")
        .pointer_events(PointerEvents::Auto)
        .flex_row()
        .items_center()
        .gap_2()
        .px_2p5()
        .py_1()
        .rounded_full()
        .border_1()
        .border_color(move || reader_color("reader-overlay-border"))
        .bg(move || reader_color("reader-overlay"))
        .shadow_lg()
        .child(reader_icon_button(
            icons::CHEVRON_LEFT,
            move || {
                Some(if !h_l_a11y.is_scroll() && (h_l_a11y.rtl)() {
                    tr("ReaderNext")
                } else {
                    tr("ReaderPrev")
                })
            },
            move || {
                if !h_l_tip.is_scroll() && (h_l_tip.rtl)() {
                    tr("ReaderNext")
                } else {
                    tr("ReaderPrev")
                }
            },
            move || h_l_dis.image_count() == 0,
            move || {
                if h_l_go.is_scroll() {
                    let cur = untracked(|| (h_l_go.page)());
                    let target = cur.saturating_sub(1);
                    (h_l_go.set_page)(target);
                    list_prev.scroll_to_index(
                        target as u32,
                        percentage(0.0),
                        px(0.0),
                        !reduce_motion(),
                    );
                } else {
                    (h_l_go.prev_page)();
                }
            },
        ))
        .child(page_jump_popover(
            h_jump,
            page_jump_open,
            page_jump_draft,
            list_jump,
        ))
        .child(reader_icon_button(
            icons::CHEVRON_RIGHT,
            move || {
                Some(if !h_r_a11y.is_scroll() && (h_r_a11y.rtl)() {
                    tr("ReaderPrev")
                } else {
                    tr("ReaderNext")
                })
            },
            move || {
                if !h_r_tip.is_scroll() && (h_r_tip.rtl)() {
                    tr("ReaderPrev")
                } else {
                    tr("ReaderNext")
                }
            },
            move || h_r_dis.image_count() == 0,
            move || {
                if h_r_go.is_scroll() {
                    let total = untracked(|| h_r_go.image_count());
                    if total == 0 {
                        return;
                    }
                    let cur = untracked(|| (h_r_go.page)());
                    let target = (cur + 1).min(total - 1);
                    (h_r_go.set_page)(target);
                    list_next.scroll_to_index(
                        target as u32,
                        percentage(0.0),
                        px(0.0),
                        !reduce_motion(),
                    );
                } else {
                    (h_r_go.next_page)();
                }
            },
        ))
        .child(when(
            {
                let has_save = h_save_cb.is_some();
                move || has_save
            },
            move || {
                let h_sd = h_save_dis.clone();
                let h_sp = h_save_page.clone();
                let cb = h_save_cb.clone();
                reader_icon_button(
                    icons::DOWNLOAD,
                    move || Some(tr("ReaderSaveImage")),
                    move || tr("ReaderSaveImage"),
                    move || h_sd.image_count() == 0,
                    move || {
                        if let Some(save) = &cb {
                            save(untracked(|| (h_sp.page)()));
                        }
                    },
                )
            },
        ));

    let container = view()
        .absolute()
        .bottom(move || px(reader_safe_insets().bottom + 16.0))
        .left_0()
        .right_0()
        .pl(move || px(reader_safe_insets().bottom_corner_horizontal().0))
        .pr(move || px(reader_safe_insets().bottom_corner_horizontal().1))
        .items_center()
        .z_index(20)
        .pointer_events(PointerEvents::BoxNone);

    if reduce_motion() {
        container.child(pill)
    } else {
        let enter = motion().entering(MotionPreset::FadeInUp);
        container.child(pill.bind_motion(&enter))
    }
}

/// Full-bleed immersive comic/manga reader supporting Scroll & PageFlip modes.
pub fn manga_reader_screen(win: WindowRef, host: MangaReaderHost) -> impl IntoElement {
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

    // Reset scroll/overscroll state whenever chapter changes
    let h_reset_ch = host.clone();
    let at_top_reset = Rc::clone(&at_top);
    let at_bot_reset = Rc::clone(&at_bottom);
    let wheel_os_reset = Rc::clone(&wheel_overscroll);
    let pull_reset = raw_pull_y.clone();
    effect(move || {
        let _ = (h_reset_ch.chapter_index)();
        scroll_offset_y.replace(0.0);
        at_top_reset.set(true);
        at_bot_reset.set(false);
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
        let scroll_list_ref = scroll_list_ref.clone();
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
                    when: When::Always,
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

            let list_left = scroll_list_ref.clone();
            let h_left = h_keys.clone();
            on_key_with("left", repeat_opts, move |_| {
                if h_left.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = (scroll_offset_y.get() - step).max(0.0);
                    scroll_offset_y.replace(next);
                    list_left.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    (h_left.prev_page)();
                }
            });

            let list_right = scroll_list_ref.clone();
            let h_right = h_keys.clone();
            on_key_with("right", repeat_opts, move |_| {
                if h_right.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_right.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    (h_right.next_page)();
                }
            });

            let list_up = scroll_list_ref.clone();
            let h_up = h_keys.clone();
            on_key_with("up", repeat_opts, move |_| {
                if h_up.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = (scroll_offset_y.get() - step).max(0.0);
                    scroll_offset_y.replace(next);
                    list_up.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    (h_up.prev_page)();
                }
            });

            let list_down = scroll_list_ref.clone();
            let h_down = h_keys.clone();
            on_key_with("down", repeat_opts, move |_| {
                if h_down.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_down.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    (h_down.next_page)();
                }
            });

            let list_space = scroll_list_ref.clone();
            let h_space = h_keys.clone();
            on_key_with("space", repeat_opts, move |_| {
                if h_space.is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.85).max(320.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_space.scroll_to(point(px(0.0), px(next)), !reduce_motion());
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

    let list_for_scroll = scroll_list_ref.clone();
    let list_for_pill = scroll_list_ref;
    let at_top_wheel = Rc::clone(&at_top);
    let at_top_scroll = Rc::clone(&at_top);
    let at_bottom_wheel = Rc::clone(&at_bottom);
    let at_bottom_scroll = Rc::clone(&at_bottom);
    let pull_wheel = raw_pull_y.clone();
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
    let h_sb_txt = host;

    view()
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
                if !reduce_motion() {
                    pull_wheel.set(-(acc * 1.1).min(240.0));
                }
                wheel_overscroll_ready.set(acc >= 140.0);
                let reset_seq = wheel_reset_gen.get().wrapping_add(1);
                wheel_reset_gen.set(reset_seq);
                if acc >= 220.0 {
                    wheel_overscroll.set(0.0);
                    wheel_overscroll_ready.set(false);
                    if reduce_motion() {
                        pull_wheel.set(0.0);
                    } else {
                        pull_wheel.spring(0.0, Spring::new(260.0).damping_ratio(0.88));
                    }
                    let hn = h_wheel.clone();
                    spawn(async move {
                        (hn.next_chapter)();
                    });
                } else {
                    let gen_rc = Rc::clone(&wheel_reset_gen);
                    let acc_rc = Rc::clone(&wheel_overscroll);
                    let pw = pull_wheel.clone();
                    spawn(async move {
                        timer(Duration::from_millis(320)).await;
                        if gen_rc.get() == reset_seq {
                            acc_rc.set(0.0);
                            wheel_prev_ready.set(false);
                            wheel_overscroll_ready.set(false);
                            if reduce_motion() {
                                pw.set(0.0);
                            } else {
                                pw.spring(0.0, Spring::new(260.0).damping_ratio(0.88));
                            }
                        }
                    });
                }
            } else if at_top_wheel.get()
                && dy < 0.0
                && untracked(|| (h_wheel.has_prev_chapter)())
            {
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
                if !reduce_motion() {
                    pull_wheel.set((mag * 1.1).min(240.0));
                }
                wheel_prev_ready.set(mag >= 140.0);
                let reset_seq = wheel_reset_gen.get().wrapping_add(1);
                wheel_reset_gen.set(reset_seq);
                if mag >= 220.0 {
                    wheel_overscroll.set(0.0);
                    wheel_prev_ready.set(false);
                    if reduce_motion() {
                        pull_wheel.set(0.0);
                    } else {
                        pull_wheel.spring(0.0, Spring::new(260.0).damping_ratio(0.88));
                    }
                    let hp = h_wheel.clone();
                    spawn(async move {
                        (hp.prev_chapter)();
                    });
                } else {
                    let gen_rc = Rc::clone(&wheel_reset_gen);
                    let acc_rc = Rc::clone(&wheel_overscroll);
                    let pw = pull_wheel.clone();
                    spawn(async move {
                        timer(Duration::from_millis(320)).await;
                        if gen_rc.get() == reset_seq {
                            acc_rc.set(0.0);
                            wheel_prev_ready.set(false);
                            wheel_overscroll_ready.set(false);
                            if reduce_motion() {
                                pw.set(0.0);
                            } else {
                                pw.spring(0.0, Spring::new(260.0).damping_ratio(0.88));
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
                if reduce_motion() {
                    pull_wheel.set(0.0);
                } else {
                    pull_wheel.spring(0.0, Spring::new(260.0).damping_ratio(0.88));
                }
            }
        })
        .child(
            view()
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
                                        .style_when(|| !reduce_motion(), |s| s.animate_spin())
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
                        let h_empty_chk = h_body.clone();
                        let h_empty_hud = h_body.clone();
                        let h_mode = h_body.clone();
                        let list_ref = list_for_scroll.clone();
                        let at_top_outer = Rc::clone(&at_top_scroll);
                        let at_bot_outer = Rc::clone(&at_bottom_scroll);
                        let pull_outer = pull_scroll.clone();
                        when(
                            move || h_empty_chk.image_count() == 0,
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
                            let list_ref = list_ref.clone();
                            let at_top_sc = Rc::clone(&at_top_outer);
                            let at_bot_sc = Rc::clone(&at_bot_outer);
                            let pull_sc = pull_outer.clone();
                            when(
                                move || h_is_sc.is_scroll(),
                                move || {
                                    let h_ch_key = h_sc.clone();
                                    let h_sc_inner = h_sc.clone();
                                    let list_inner = list_ref.clone();
                                    let at_top_inner = Rc::clone(&at_top_sc);
                                    let at_bot_inner = Rc::clone(&at_bot_sc);
                                    let pull_inner = pull_sc.clone();
                                    // Key scroll_reader_view per chapter so NSH mounts a fresh VirtualList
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
                                                viewport,
                                                zoom,
                                                list_inner.clone(),
                                                scroll_offset_y,
                                                Rc::clone(&at_top_inner),
                                                Rc::clone(&at_bot_inner),
                                                pull_inner.clone(),
                                                wheel_prev_ready,
                                                wheel_overscroll_ready,
                                            ))
                                            .into_element()
                                    })
                                },
                            )
                            .otherwise(move || {
                                pageflip_reader_view(h_pf.clone(), viewport, zoom, pan)
                            })
                        })
                    }),
                ),
        )
        .child(when(
            move || (h_top_vis.hud_visible)(),
            move || hud_top_bar(win.clone(), h_top.clone(), zoom, pan),
        ))
        .child(when(
            move || (h_bot_vis.hud_visible)(),
            move || {
                hud_bottom_pill(
                    h_bot.clone(),
                    page_jump_open,
                    page_jump_draft,
                    list_for_pill.clone(),
                )
            },
        ))
        .child(reader_status_bar(
            Rc::new(move || (h_sb_act.is_active)()),
            Rc::new(move || (h_sb_vis.show_status_bar)() && !(h_sb_vis.hud_visible)()),
            Rc::new(move || {
                let total = h_sb_txt.image_count();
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
        ))
}
