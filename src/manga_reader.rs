//! Immersive distraction-free comic/manga reader (`Scroll` & `PageFlip` modes,
//! single/double spread with RTL support, zoom & drag pan, floating HUD,
//! Chapter Picker, Quick Settings & Page Jump popovers, and scoped keyboard shortcuts).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::i18n::bento_locale;
use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{icons, radius, MOTION_FAST_MS, MOTION_INSTANT_MS};
use nsh_base::{button, input, theme, PopoverEvent};
use nsh_core::element::desktop::{title_bar, WindowRef};
use nsh_core::element::{ImageSrc, StyleRefinement};
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::hud::{
    reader_color, reader_dark, reader_focus_ring, reader_hint_tooltip, reader_icon_button,
    reader_icon_button_reactive_icon, reader_segmented_group, reader_segmented_item,
    reader_styled_popover, reader_svg_icon, reader_toggle_switch, reader_window_controls,
};
use crate::i18n::{pages_count, tr};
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

fn scroll_reader_view(
    host: MangaReaderHost,
    viewport: Signal<(f32, f32)>,
    zoom: Signal<f32>,
    scroll_list_ref: ElementRef,
    scroll_offset_y: Stored<f32>,
) -> impl IntoElement {
    let initial_idx = untracked(|| (host.page)());
    let h_count = host.clone();
    let h_item = host.clone();
    let h_keys = host.clone();
    let h_view = host;

    virtual_list(
        move || h_count.image_count(),
        move |at| {
            let h_loaded = h_item.clone();
            let h_hud = h_item.clone();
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
                .py_1()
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
    .viewability(Viewability {
        view_area_coverage_threshold: None,
        item_visible_threshold: Some(percentage(0.25)),
    })
    .on_viewable_items_change(move |items: &ViewableItems| {
        if let Some((first, last)) = items.viewable {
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
    })
    .element_ref(&scroll_list_ref)
    .flex_1()
    .w_full()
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
    let drag_moved: Rc<Cell<bool>> = Rc::new(Cell::new(false));

    let dl_down = Rc::clone(&drag_last);
    let dm_down = Rc::clone(&drag_moved);
    let dl_move = Rc::clone(&drag_last);
    let dm_move = Rc::clone(&drag_moved);
    let dl_up = Rc::clone(&drag_last);
    let dl_press_up = Rc::clone(&drag_last);

    let dm_left = Rc::clone(&drag_moved);
    let dm_center = Rc::clone(&drag_moved);
    let dm_right = Rc::clone(&drag_moved);

    let h_dbl = host.clone();
    let h_spread = host.clone();
    let h_single = host.clone();
    let h_prev = host.clone();
    let h_hud = host.clone();
    let h_next = host;

    view()
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .on_press_down(move |e: &PressEvent| {
            if zoom.get_untracked() > 1.0 {
                dl_down.set(Some((e.page_position.x.0, e.page_position.y.0)));
                dm_down.set(false);
            }
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if e.pressed_button == Some(MouseButton::Left) && zoom.get_untracked() > 1.0 {
                let x = e.page_position.x.0;
                let y = e.page_position.y.0;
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
            }
        })
        .on_mouse_up(move |_: &MouseEvent| {
            dl_up.set(None);
        })
        .on_press_up(move || {
            dl_press_up.set(None);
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
                                (h_prev.prev_page)();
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
                                (h_next.next_page)();
                            }
                        }),
                ),
        )
}

fn chapter_picker_popover(host: MangaReaderHost) -> impl IntoElement {
    let h_name = host.clone();
    let h_open = host.clone();
    let h_open_change = host.clone();
    let h_chs = host.clone();
    let h_item = host;

    let trigger = button()
        .accessibility_label(move || Some(tr("ReaderChapters")))
        .h(px(30.0))
        .max_w(px(320.0))
        .px_3()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(radius)
        .border_1()
        .border_color(move || reader_color("reader-overlay-border"))
        .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
        .focus_visible(reader_focus_ring)
        .child(
            text(move || (h_name.current_chapter_name)())
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(1)
                .text_color(move || reader_color("reader-overlay-foreground")),
        )
        .child(reader_svg_icon(icons::CHEVRON_DOWN, 13.0, move || {
            reader_color("reader-overlay-muted")
        }));

    view().window_drag(false).child(
        reader_styled_popover()
            .open(move || Some((h_open.chapter_picker_open)()))
            .on_open_change(move |e: &PopoverEvent| {
                if let PopoverEvent::OpenChange(open, _) = e {
                    (h_open_change.set_chapter_picker_open)(*open);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::Center)
            .popup_style(|s| {
                s.w(px(280.0))
                    .p_2()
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
                    .test_id("reader-chapter-picker-popup")
                    .gap_2()
                    .child(
                        text(move || tr("ReaderChapters"))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .px_1()
                            .text_color(move || reader_color("reader-overlay-muted")),
                    )
                    .child(
                        scroll().max_h(px(320.0)).child(view().gap_1().child(each(
                            move || (h_chs.chapters)(),
                            |c| c.id.clone(),
                            move |ch, idx| {
                                let h_idx = h_item.clone();
                                let h_go = h_item.clone();
                                let is_active = move || idx.get() == (h_idx.chapter_index)();
                                let is_active2 = is_active.clone();
                                let is_active3 = is_active.clone();
                                let is_active4 = is_active.clone();
                                let is_active5 = is_active.clone();
                                button()
                                    .on_press(move || {
                                        (h_go.go_to_chapter)(idx.get_untracked());
                                    })
                                    .selected(is_active)
                                    .accessibility_label(move || {
                                        Some(SharedString::from(ch.get().name))
                                    })
                                    .w_full()
                                    .min_h(px(32.0))
                                    .px_2p5()
                                    .py_1p5()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .rounded(px(6.0))
                                    .style_when(is_active2, |s| {
                                        s.bg(move || reader_dark(theme().primary))
                                    })
                                    .hover(move |s| {
                                        let is_active3 = is_active3.clone();
                                        s.bg(move || {
                                            if is_active3() {
                                                reader_dark(theme().primary)
                                            } else {
                                                reader_color("reader-overlay-border")
                                            }
                                        })
                                    })
                                    .focus_visible(reader_focus_ring)
                                    .child(
                                        text(move || ch.get().name)
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .number_of_lines(1)
                                            .text_xs()
                                            .text_color(move || {
                                                if is_active4() {
                                                    reader_dark(theme().primary_foreground)
                                                } else {
                                                    reader_color("reader-overlay-foreground")
                                                }
                                            }),
                                    )
                                    .child(when(
                                        move || ch.get().page_count.is_some(),
                                        move || {
                                            let is_active5 = is_active5.clone();
                                            text(move || {
                                                pages_count(
                                                    bento_locale(),
                                                    ch.get().page_count.unwrap_or(0),
                                                )
                                            })
                                            .text_xs()
                                            .tabular_nums()
                                            .text_color(move || {
                                                if is_active5() {
                                                    reader_dark(theme().primary_foreground)
                                                } else {
                                                    reader_color("reader-overlay-muted")
                                                }
                                            })
                                        },
                                    ))
                            },
                        ))),
                    ),
            ),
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
    let trigger = button()
        .accessibility_label(move || Some(tr("ReaderSettings")))
        .w(px(32.0))
        .h(px(32.0))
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
    let h_l = host.clone();
    let h_rtl_c = host.clone();
    let h_rtl_s = host.clone();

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
        .h(move || px(title_bar().top.0.max(48.0)))
        .pl(move || px(title_bar().left.0 + 12.0))
        .pr(move || px(title_bar().right.0 + 12.0))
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
                .child(reader_icon_button_reactive_icon(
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
    let h_r_go = host;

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
        ));

    let container = view()
        .absolute()
        .bottom(px(20.0))
        .left_0()
        .right_0()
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
    let last_wheel_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));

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

    let h_wheel = host.clone();
    let h_load = host.clone();
    let h_load_hud = host.clone();
    let h_body = host.clone();
    let h_top_vis = host.clone();
    let h_top = host.clone();
    let h_bot_vis = host.clone();
    let h_bot = host;

    view()
        .test_id("reader-canvas")
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(move || reader_color("reader-canvas"))
        .on_layout(move |bounds: &Bounds<Points>| {
            let w = bounds.size.width.0.max(200.0);
            let h = bounds.size.height.0.max(200.0);
            let cur = viewport.get_untracked();
            if (cur.0 - w).abs() > 0.5 || (cur.1 - h).abs() > 0.5 {
                viewport.set((w, h));
            }
        })
        .on_wheel(move |e: &WheelEvent| {
            let (_, dy) = e.delta.xy();
            if dy.abs() <= 0.001 {
                return;
            }
            if e.modifiers.ctrl {
                let delta = if dy < 0.0 { 0.15 } else { -0.15 };
                let next = clamp_zoom(zoom.get_untracked() + delta);
                zoom.set(next);
                if next <= 1.0 {
                    pan.set((0.0, 0.0));
                }
                return;
            }
            if !h_wheel.is_scroll() {
                let now = Instant::now();
                let allow = last_wheel_turn
                    .get()
                    .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(250));
                if allow {
                    last_wheel_turn.set(Some(now));
                    if dy > 0.0 {
                        (h_wheel.next_page)();
                    } else {
                        (h_wheel.prev_page)();
                    }
                }
            }
        })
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
                    when(
                        move || h_is_sc.is_scroll(),
                        move || {
                            scroll_reader_view(
                                h_sc.clone(),
                                viewport,
                                zoom,
                                list_ref.clone(),
                                scroll_offset_y,
                            )
                        },
                    )
                    .otherwise(move || pageflip_reader_view(h_pf.clone(), viewport, zoom, pan))
                })
            }),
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
}
