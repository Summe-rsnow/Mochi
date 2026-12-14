//! Continuous vertical scroll surface for [super::manga_reader_screen].

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::motion::{
    drag_release_spring, effective_duration_for, effective_scale, is_reduced_motion, MotionToken,
    PRESS_SCALE,
};
use bento::ui::{icons, radius};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use nsh_core::PanActivation;

use crate::hud::{reader_color, reader_dark, reader_focus_ring, reader_svg_icon};
use crate::i18n::tr;
use crate::models::FitMode;

use super::{
    fit_height_for_scroll, fit_max_width_for_scroll, fit_width_for_scroll, MangaReaderHost,
};

fn dispatch_page_requests(
    host: &MangaReaderHost,
    images_memo: Memo<Vec<String>>,
    first: usize,
    last: usize,
    prefetch_paused: Memo<bool>,
    prioritize_visible: &Option<Rc<dyn Fn(&[usize])>>,
) {
    images_memo.with_untracked(|imgs| {
        if imgs.is_empty() {
            return;
        }
        let clamped_first = first.min(imgs.len() - 1);
        let clamped_last = last.min(imgs.len() - 1).max(clamped_first);
        if let Some(prio) = prioritize_visible {
            let visible: Vec<usize> = (clamped_first..=clamped_last).collect();
            prio(&visible);
        }
        // Foreground visible pages always request before prefetch window.
        for path in imgs
            .iter()
            .take(clamped_last + 1)
            .skip(clamped_first)
        {
            (host.request_image)(path);
        }
        if !prefetch_paused.get_untracked() && clamped_last + 1 < imgs.len() {
            let end = (clamped_last + 4).min(imgs.len() - 1);
            for path in imgs.iter().take(end + 1).skip(clamped_last + 1) {
                (host.request_image)(path);
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn scroll_reader_view(
    host: MangaReaderHost,
    images_memo: Memo<Vec<String>>,
    image_count_memo: Memo<usize>,
    viewport: Signal<(f32, f32)>,
    zoom: Signal<f32>,
    scroll_list_ref: ElementRef,
    scroll_offset_y: Stored<f32>,
    at_top: Rc<Cell<bool>>,
    at_bottom: Rc<Cell<bool>>,
    raw_pull_y: AnimatedValue,
    wheel_prev_ready: Signal<bool>,
    wheel_overscroll_ready: Signal<bool>,
    prefetch_paused: Memo<bool>,
    prioritize_visible: Option<Rc<dyn Fn(&[usize])>>,
) -> impl IntoElement {
    let (initial_idx, initial_cnt) = untracked(|| {
        let cnt = image_count_memo.get_untracked();
        if cnt == 0 {
            (0, 0)
        } else {
            ((host.page)().min(cnt - 1), cnt)
        }
    });
    let mounted_at = Instant::now();
    let initial_settled = Rc::new(Cell::new(initial_idx == 0));
    scroll_offset_y.replace(0.0);
    at_top.set(initial_idx == 0);
    at_bottom.set(initial_cnt > 0 && initial_idx + 1 >= initial_cnt);
    raw_pull_y.set(0.0);

    let h_item = host.clone();
    let h_view = host.clone();
    let h_scroll = host.clone();
    let h_hd_has = host.clone();
    let h_hd_prev = host.clone();
    let h_ft_has = host.clone();
    let h_ft_next = host.clone();
    let h_pan_en = host.clone();
    let h_pan_next = host;

    let last_viewable_at: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let last_viewable_scroll = last_viewable_at.clone();
    let last_viewable_range: Rc<Cell<Option<(usize, usize)>>> = Rc::new(Cell::new(None));
    let last_viewable_range_scroll = Rc::clone(&last_viewable_range);
    let at_top_scroll = Rc::clone(&at_top);
    let at_bottom_scroll = Rc::clone(&at_bottom);
    let at_top_pan = Rc::clone(&at_top);
    let at_bottom_pan = Rc::clone(&at_bottom);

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
                                h.go_prev_chapter_at_end();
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
                        .transition_transform()
                        .duration(move || effective_duration_for(MotionToken::Press))
                        .active(|s| s.scale(move || effective_scale(PRESS_SCALE)))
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
                                .transition_transform()
                                .duration(move || effective_duration_for(MotionToken::Press))
                                .active(|s| s.scale(move || effective_scale(PRESS_SCALE)))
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

    let prio_viewable = prioritize_visible.clone();
    let prio_scroll = prioritize_visible;

    let list_el = list(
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
    .keys(move || images_memo.get())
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
            // Guard initial mount measurement right after switching chapters so page 1,
            // resume offset, or last page isn't clobbered before List settles.
            if mounted_at.elapsed() < Duration::from_millis(180) {
                if initial_idx == 0 {
                    if scroll_offset_y.get() <= 2.0 && first > 0 {
                        return;
                    }
                } else if !initial_settled.get() {
                    if (first..=last).contains(&initial_idx) {
                        initial_settled.set(true);
                    } else {
                        return;
                    }
                }
            } else if !initial_settled.get() {
                initial_settled.set(true);
            }
            last_viewable_at.set(Some(Instant::now()));
            last_viewable_range.set(Some((first, last)));
            (h_view.set_page)(first);
            dispatch_page_requests(
                &h_view,
                images_memo,
                first,
                last,
                prefetch_paused,
                &prio_viewable,
            );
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
        let viewable = last_viewable_range_scroll.get();
        let at_first_page = viewable.map_or(
            untracked(|| (h_scroll.page)()) == 0,
            |(first, _)| first == 0,
        );
        let at_last_page = viewable.map_or(
            untracked(|| (h_scroll.page)()) + 1 >= total,
            |(_, last)| last + 1 >= total,
        );
        let near_top = y <= 8.0 && at_first_page;
        let near_bottom = (max_scroll <= 2.0 || y >= max_scroll - 8.0) && at_last_page;
        at_top_scroll.set(near_top);
        at_bottom_scroll.set(near_bottom);
        if max_scroll <= 1.0 {
            return;
        }
        if y <= 2.0 && mounted_at.elapsed() < Duration::from_millis(180) {
            return;
        }
        let estimated = if y <= 2.0 && at_first_page {
            Some(0usize)
        } else if y >= max_scroll - 2.0 && at_last_page {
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
            dispatch_page_requests(
                &h_scroll,
                images_memo,
                target,
                target,
                prefetch_paused,
                &prio_scroll,
            );
        }
    })
    .scrollbar(false)
    .element_ref(&scroll_list_ref)
    .flex_1()
    .w_full();

    let pull_end = raw_pull_y.clone();
    let inner_wrap = view()
        .flex_1()
        .w_full()
        .h_full()
        .child(list_el)
        .bind_translate_y(&damped_pull_y);

    view()
        .flex_1()
        .w_full()
        .h_full()
        .overflow_hidden()
        .pan_enabled(move || (h_pan_en.has_next_chapter)() || (h_pan_en.has_prev_chapter)())
        .pan_activation(PanActivation::vertical(px(8.0), px(24.0)))
        .pan_values(None, Some(&raw_pull_y))
        .on_pan_end(move |e: &PanEvent| {
            if is_reduced_motion() {
                pull_end.set(0.0);
            } else {
                pull_end.spring(0.0, drag_release_spring());
            }
            if !e.cancelled {
                if at_bottom_pan.get()
                    && (e.translation.y.0 <= -68.0 || e.velocity_y <= -380.0)
                    && untracked(|| (h_pan_next.has_next_chapter)())
                {
                    let hn = h_pan_next.clone();
                    spawn(async move {
                        (hn.next_chapter)();
                    });
                } else if at_top_pan.get()
                    && (e.translation.y.0 >= 68.0 || e.velocity_y >= 380.0)
                    && untracked(|| (h_pan_next.has_prev_chapter)())
                {
                    let hp = h_pan_next.clone();
                    spawn(async move {
                        hp.go_prev_chapter_at_end();
                    });
                }
            }
        })
        .child(inner_wrap)
}