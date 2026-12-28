//! Chapter picker and quick settings popovers for the manga reader HUD.

use std::rc::Rc;

use bento::motion::{
    MotionToken, PRESS_ICON_SCALE, PRESS_SCALE, effective_duration_for, effective_scale,
};
use bento::shell::is_mobile_platform;
use bento::ui::{apply_bottom_sheet_horizontal_padding, icons, radius};
use nsh_base::button;
use nsh_core::prelude::*;

use crate::hud::{
    reader_adaptive_popover_or_sheet_live_preview, reader_chapter_picker, reader_color,
    reader_focus_ring, reader_hint_tooltip, reader_icon_button, reader_orientation_picker,
    reader_segmented_group, reader_segmented_group_full, reader_segmented_item,
    reader_segmented_item_fill, reader_svg_icon, reader_toggle_switch,
};
use crate::i18n::tr;
use crate::models::{FitMode, PageLayout, ReadingMode};

use super::super::{MangaReaderHost, clamp_zoom};

pub(super) fn chapter_picker_popover(host: MangaReaderHost) -> impl IntoElement {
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

pub(super) fn quick_settings_row(
    label_key: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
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

pub(super) fn quick_settings_popover(
    host: MangaReaderHost,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
) -> impl IntoElement {
    let is_mobile = is_mobile_platform();
    let trigger_sz = if is_mobile { 48.0 } else { 32.0 };
    let h_open_btn = host.clone();
    let mut trigger = button()
        .accessibility_label(move || Some(tr("ReaderSettings")))
        .w(px(trigger_sz))
        .h(px(trigger_sz))
        .items_center()
        .justify_center()
        .rounded(radius)
        .transition_transform()
        .duration(move || effective_duration_for(MotionToken::Press))
        .active(|s| s.scale(move || effective_scale(PRESS_ICON_SCALE)))
        .focus_visible(reader_focus_ring)
        .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
        .child(reader_svg_icon(
            icons::SLIDERS,
            if is_mobile { 18.0 } else { 16.0 },
            move || reader_color("reader-overlay-foreground"),
        ));
    if is_mobile {
        trigger = trigger.on_press(move || {
            (h_open_btn.set_quick_settings_open)(!(h_open_btn.quick_settings_open)());
        });
    }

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

    let h_fit = host.clone();
    let fit_item = move |mode: FitMode, key: &'static str| {
        let hc = h_fit.clone();
        let hs = h_fit.clone();
        reader_segmented_item_fill(
            move || (hc.fit_mode)() == mode,
            move || tr(key),
            move || (hs.set_fit_mode)(mode),
        )
    };

    let reset_h = if is_mobile { 48.0 } else { 28.0 };

    let mut wrap = view().window_drag(false).flex_shrink_0();
    if !is_mobile {
        wrap = wrap.tooltip(reader_hint_tooltip(move || tr("ReaderSettings")));
    }

    wrap.child(reader_adaptive_popover_or_sheet_live_preview(
        move || (h_open.quick_settings_open)(),
        move |open| (h_open_ch.set_quick_settings_open)(open),
        move || tr("ReaderSettings"),
        Placement::Bottom,
        Align::End,
        6.0,
        312.0,
        0.48,
        is_mobile,
        trigger,
        move || {
            let h_m1 = h_m1.clone();
            let h_m2 = h_m2.clone();
            let h_m3 = h_m3.clone();
            let h_m4 = h_m4.clone();
            let h_m_pf = h_m_pf.clone();
            let h_m_sc = h_m_sc.clone();
            let h_l = h_l.clone();
            let h_gap_c = h_gap_c.clone();
            let h_gap_s = h_gap_s.clone();
            let h_rtl_c = h_rtl_c.clone();
            let h_rtl_s = h_rtl_s.clone();
            let h_sb_c = h_sb_c.clone();
            let h_sb_s = h_sb_s.clone();

            let body = view()
                .test_id("reader-quick-settings-popup")
                .w_full()
                .gap_2p5()
                .child(when(
                    || !is_mobile_platform(),
                    || {
                        text(move || tr("ReaderSettings"))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || reader_color("reader-overlay-foreground"))
                    },
                ))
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
                .child(
                    view()
                        .gap_1p5()
                        .child(
                            text(move || tr("ReaderFit"))
                                .text_xs()
                                .text_color(move || reader_color("reader-overlay-muted")),
                        )
                        .child(
                            reader_segmented_group_full()
                                .child(fit_item(FitMode::Width, "FitModeWidth"))
                                .child(fit_item(FitMode::Height, "FitModeHeight"))
                                .child(fit_item(FitMode::Best, "FitModeBest"))
                                .child(fit_item(FitMode::Actual, "FitModeActual")),
                        ),
                )
                .child(when(is_mobile_platform, || {
                    quick_settings_row("ReaderOrientation", reader_orientation_picker())
                }))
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
                                .h(px(reset_h))
                                .px_2p5()
                                .items_center()
                                .justify_center()
                                .rounded(radius)
                                .border_1()
                                .border_color(move || reader_color("reader-overlay-border"))
                                .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
                                .transition_transform()
                                .duration(move || effective_duration_for(MotionToken::Press))
                                .active(|s| s.scale(move || effective_scale(PRESS_SCALE)))
                                .focus_visible(reader_focus_ring)
                                .child(
                                    text(move || {
                                        let pct = (zoom.get() * 100.0).round() as u32;
                                        format!("{pct}%")
                                    })
                                    .text_xs()
                                    .tabular_nums()
                                    .text_color(move || reader_color("reader-overlay-foreground")),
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
                ));

            if is_mobile_platform() {
                scroll()
                    .w_full()
                    .max_h(relative(0.38))
                    .child(apply_bottom_sheet_horizontal_padding(body))
                    .into_element()
            } else {
                body.into_element()
            }
        },
    ))
}
