//! Floating top bar, bottom pill, quick settings, chapter picker, and page-jump popovers.

use std::rc::Rc;

use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{icons, radius, MOTION_FAST_MS, MOTION_INSTANT_MS};
use nsh_base::{button, input, theme, PopoverEvent};
use nsh_core::element::desktop::{title_bar, WindowRef};
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::hud::{
    reader_chapter_picker, reader_color, reader_dark, reader_focus_ring, reader_hint_tooltip,
    reader_icon_button, reader_icon_button_reactive_icon, reader_segmented_group,
    reader_segmented_item, reader_styled_popover, reader_svg_icon, reader_toggle_switch,
    reader_window_controls,
};
use crate::i18n::tr;
use crate::models::{FitMode, PageLayout, ReadingMode};

use super::{clamp_zoom, reader_safe_insets, MangaReaderHost};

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

pub(super) fn hud_top_bar(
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

pub(super) fn hud_bottom_pill(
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