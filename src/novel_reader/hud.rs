//! Floating top/bottom HUD, typography & theme settings popover, chapter picker, and illustration lightbox.

use std::rc::Rc;

use bento::motion::{
    MotionToken, OVERLAY_SHIFT_PT, PRESS_ICON_SCALE, effective_duration_for, effective_scale,
    is_glass_enabled,
};
use bento::shell::is_mobile_platform;
use bento::ui::{apply_bottom_sheet_horizontal_padding, color, icons, radius};
use nsh_base::{button, theme};
use nsh_core::element::ImageSrc;
use nsh_core::element::desktop::WindowRef;
use nsh_core::prelude::*;

use crate::hud::{
    apply_reader_glass, bind_reader_overlay_entrance,
    reader_adaptive_popover_or_sheet_live_preview, reader_chapter_picker, reader_color,
    reader_dark, reader_focus_ring, reader_hint_tooltip, reader_icon_button,
    reader_orientation_picker, reader_segmented_group_full, reader_segmented_item_fill,
    reader_toggle_switch, reader_top_bar,
};
use crate::i18n::tr;
use crate::models::ReaderChapterInfo;
use crate::novel::{NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset};

use super::{NovelReaderHost, reader_safe_insets};

pub(super) fn novel_top_hud(
    win: WindowRef,
    host: NovelReaderHost,
    chapters_memo: Memo<Vec<ReaderChapterInfo>>,
    chapter_count: Memo<usize>,
) -> impl IntoElement {
    let h_vis = host.clone();
    when(
        move || (h_vis.hud_visible)(),
        move || {
            let h_prev_dis = host.clone();
            let h_next_dis = host.clone();
            let h_cur_name = host.clone();
            let h_picker = host.clone();
            let h_settings = host.clone();

            let cur_name_fn: Rc<dyn Fn() -> String> = Rc::new(move || {
                let idx = (h_cur_name.chapter_index)();
                chapters_memo.with(|chs| chs.get(idx).map(|c| c.name.clone()).unwrap_or_default())
            });

            reader_top_bar(
                win.clone(),
                Rc::clone(&host.go_back),
                Rc::new(move || (h_prev_dis.chapter_index)() > 0),
                Rc::clone(&host.prev_chapter),
                Rc::new(move || {
                    let total = chapter_count.get();
                    total > 0 && (h_next_dis.chapter_index)() + 1 < total
                }),
                Rc::clone(&host.next_chapter),
                Rc::new(move || chapter_count.get()),
                Rc::clone(&cur_name_fn),
                Rc::new(move || {
                    novel_chapter_picker(h_picker.clone(), chapters_memo).into_element()
                }),
                novel_settings_popover(h_settings),
            )
        },
    )
}

fn novel_chapter_picker(
    host: NovelReaderHost,
    chapters_memo: Memo<Vec<ReaderChapterInfo>>,
) -> impl IntoElement {
    let h_idx = Rc::clone(&host.chapter_index);
    let cur_name: Rc<dyn Fn() -> String> = Rc::new(move || {
        let idx = (h_idx)();
        chapters_memo.with(|chs| chs.get(idx).map(|c| c.name.clone()).unwrap_or_default())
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

    let is_mobile = is_mobile_platform();
    let trigger_sz = if is_mobile { 48.0 } else { 32.0 };
    let icon_sz = if is_mobile { 18.0 } else { 16.0 };

    let mut trigger_wrap = view().window_drag(false).flex_shrink_0();
    if !is_mobile {
        trigger_wrap = trigger_wrap.tooltip(reader_hint_tooltip(move || tr("ReaderSettings")));
    }

    let trigger = trigger_wrap.child(
        button()
            .on_press(move || (h_toggle.set_quick_settings_open)(!(h_toggle.quick_settings_open)()))
            .accessibility_label(move || Some(tr("ReaderSettings")))
            .w(px(trigger_sz))
            .h(px(trigger_sz))
            .items_center()
            .justify_center()
            .rounded(radius)
            .transition_transform()
            .duration(move || effective_duration_for(MotionToken::Press))
            .active(|s| s.scale(move || effective_scale(PRESS_ICON_SCALE)))
            .hover(|s| s.bg(move || reader_dark(theme().secondary)))
            .focus_visible(reader_focus_ring)
            .child(
                svg(ImageSrc::svg_markup(icons::TYPE))
                    .size(px(icon_sz))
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

    let h_mode = host.clone();
    let mode_btn = move |mode: NovelPageMode, key: &'static str| {
        let hc = h_mode.clone();
        let hs = h_mode.clone();
        reader_segmented_item_fill(
            move || (hc.settings)().page_mode == mode,
            move || tr(key),
            move || (hs.set_page_mode)(mode),
        )
    };

    let h_cols = host.clone();
    let col_btn = move |cols: NovelColumns, key: &'static str| {
        let hc = h_cols.clone();
        let hs = h_cols.clone();
        reader_segmented_item_fill(
            move || (hc.settings)().columns == cols,
            move || tr(key),
            move || (hs.set_columns)(cols),
        )
    };

    let settings_tab = signal(0u8);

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

    view()
        .window_drag(false)
        .child(reader_adaptive_popover_or_sheet_live_preview(
            move || (h_open.quick_settings_open)(),
            move |open| (h_open_change.set_quick_settings_open)(open),
            move || tr("ReaderSettings"),
            Placement::Bottom,
            Align::End,
            6.0,
            320.0,
            0.46,
            is_mobile,
            trigger,
            move || {
                let theme_sw_fn = theme_swatch.clone();
                let mode_btn_fn = mode_btn.clone();
                let col_btn_fn = col_btn.clone();

                let body = view()
                    .test_id("novel-quick-settings-popup")
                    .w_full()
                    .gap_2p5()
                    .child(
                        reader_segmented_group_full()
                            .child(reader_segmented_item_fill(
                                move || settings_tab.get() == 0,
                                move || tr("NovelSettingsTabLayout"),
                                move || settings_tab.set(0),
                            ))
                            .child(reader_segmented_item_fill(
                                move || settings_tab.get() == 1,
                                move || tr("NovelSettingsTabMore"),
                                move || settings_tab.set(1),
                            )),
                    )
                    .child(
                        when(
                            move || settings_tab.get() == 0,
                            move || {
                                let ts = theme_sw_fn.clone();
                                let cb = col_btn_fn.clone();
                                let h_fs_v = h_fs_v.clone();
                                let h_fs_d = h_fs_d.clone();
                                let h_fs_i = h_fs_i.clone();
                                let h_lh_v = h_lh_v.clone();
                                let h_lh_d = h_lh_d.clone();
                                let h_lh_i = h_lh_i.clone();
                                view()
                                    .gap_2p5()
                                    .child(
                                        view()
                                            .gap_1p5()
                                            .child(
                                                text(move || tr("NovelTheme"))
                                                    .text_xs()
                                                    .text_color(move || {
                                                        reader_color("reader-overlay-muted")
                                                    }),
                                            )
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .gap_1p5()
                                                    .child(ts(
                                                        NovelThemePreset::Paper,
                                                        "NovelThemePaper",
                                                    ))
                                                    .child(ts(
                                                        NovelThemePreset::Sepia,
                                                        "NovelThemeSepia",
                                                    ))
                                                    .child(ts(
                                                        NovelThemePreset::Green,
                                                        "NovelThemeGreen",
                                                    ))
                                                    .child(ts(
                                                        NovelThemePreset::Slate,
                                                        "NovelThemeSlate",
                                                    ))
                                                    .child(ts(
                                                        NovelThemePreset::Oled,
                                                        "NovelThemeOled",
                                                    )),
                                            ),
                                    )
                                    .child(stepper_row(
                                        "NovelFontSize",
                                        Rc::new(move || {
                                            format!("{}pt", (h_fs_v.settings)().font_size)
                                        }),
                                        Rc::new(move || {
                                            (h_fs_d.set_font_size)(
                                                (h_fs_d.settings)().font_size.saturating_sub(1),
                                            )
                                        }),
                                        Rc::new(move || {
                                            (h_fs_i.set_font_size)(
                                                (h_fs_i.settings)().font_size + 1,
                                            )
                                        }),
                                    ))
                                    .child(stepper_row(
                                        "NovelLineHeight",
                                        Rc::new(move || {
                                            format!(
                                                "{:.1}x",
                                                (h_lh_v.settings)().line_height_pct as f32 / 100.0
                                            )
                                        }),
                                        Rc::new(move || {
                                            (h_lh_d.set_line_height_pct)(
                                                (h_lh_d.settings)()
                                                    .line_height_pct
                                                    .saturating_sub(10),
                                            )
                                        }),
                                        Rc::new(move || {
                                            (h_lh_i.set_line_height_pct)(
                                                (h_lh_i.settings)().line_height_pct + 10,
                                            )
                                        }),
                                    ))
                                    .child(
                                        view()
                                            .gap_1p5()
                                            .child(
                                                text(move || tr("NovelColumns"))
                                                    .text_xs()
                                                    .text_color(move || {
                                                        reader_color("reader-overlay-muted")
                                                    }),
                                            )
                                            .child(
                                                reader_segmented_group_full()
                                                    .child(cb(
                                                        NovelColumns::Single,
                                                        "NovelColumnsSingle",
                                                    ))
                                                    .child(cb(
                                                        NovelColumns::Double,
                                                        "NovelColumnsDouble",
                                                    )),
                                            ),
                                    )
                            },
                        )
                        .otherwise(move || {
                            let mb = mode_btn_fn.clone();
                            let h_pd_v = h_pd_v.clone();
                            let h_pd_d = h_pd_d.clone();
                            let h_pd_i = h_pd_i.clone();
                            let h_vp_v = h_vp_v.clone();
                            let h_vp_d = h_vp_d.clone();
                            let h_vp_i = h_vp_i.clone();
                            let h_pg_v = h_pg_v.clone();
                            let h_pg_d = h_pg_d.clone();
                            let h_pg_i = h_pg_i.clone();
                            let h_sc_c = h_sc_c.clone();
                            let h_sc_s = h_sc_s.clone();
                            let h_sb_c = h_sb_c.clone();
                            let h_sb_s = h_sb_s.clone();
                            view()
                                .gap_2p5()
                                .child(
                                    view()
                                        .gap_1p5()
                                        .child(
                                            text(move || tr("NovelPageMode")).text_xs().text_color(
                                                move || reader_color("reader-overlay-muted"),
                                            ),
                                        )
                                        .child(
                                            reader_segmented_group_full()
                                                .child(mb(NovelPageMode::Slide, "NovelModeSlide"))
                                                .child(mb(NovelPageMode::Cover, "NovelModeCover"))
                                                .child(mb(NovelPageMode::Fade, "NovelModeFade"))
                                                .child(mb(
                                                    NovelPageMode::Scroll,
                                                    "NovelModeScroll",
                                                )),
                                        ),
                                )
                                .child(stepper_row(
                                    "NovelPadding",
                                    Rc::new(move || format!("{}px", (h_pd_v.settings)().padding)),
                                    Rc::new(move || {
                                        (h_pd_d.set_padding)(
                                            (h_pd_d.settings)().padding.saturating_sub(4),
                                        )
                                    }),
                                    Rc::new(move || {
                                        (h_pd_i.set_padding)((h_pd_i.settings)().padding + 4)
                                    }),
                                ))
                                .child(stepper_row(
                                    "NovelVerticalPadding",
                                    Rc::new(move || {
                                        format!("{}px", (h_vp_v.settings)().vertical_padding)
                                    }),
                                    Rc::new(move || {
                                        (h_vp_d.set_vertical_padding)(
                                            (h_vp_d.settings)().vertical_padding.saturating_sub(4),
                                        )
                                    }),
                                    Rc::new(move || {
                                        (h_vp_i.set_vertical_padding)(
                                            (h_vp_i.settings)().vertical_padding + 4,
                                        )
                                    }),
                                ))
                                .child(stepper_row(
                                    "NovelParagraphSpacing",
                                    Rc::new(move || {
                                        format!("{}px", (h_pg_v.settings)().paragraph_spacing)
                                    }),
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
                                .child(when(is_mobile_platform, || {
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            text(move || tr("ReaderOrientation"))
                                                .text_xs()
                                                .text_color(move || {
                                                    reader_color("reader-overlay-muted")
                                                }),
                                        )
                                        .child(reader_orientation_picker())
                                }))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            text(move || tr("NovelConvertSc"))
                                                .text_xs()
                                                .text_color(move || {
                                                    reader_color("reader-overlay-foreground")
                                                }),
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
                                        .gap_2()
                                        .child(
                                            text(move || tr("ReaderStatusBar"))
                                                .text_xs()
                                                .text_color(move || {
                                                    reader_color("reader-overlay-foreground")
                                                }),
                                        )
                                        .child(reader_toggle_switch(
                                            move || (h_sb_c.show_status_bar)(),
                                            move || Some(tr("ReaderStatusBar")),
                                            move |v| (h_sb_s.set_show_status_bar)(v),
                                        )),
                                )
                        }),
                    );

                if is_mobile_platform() {
                    scroll()
                        .w_full()
                        .max_h(relative(0.36))
                        .child(apply_bottom_sheet_horizontal_padding(body))
                        .into_element()
                } else {
                    body.into_element()
                }
            },
        ))
}

pub(super) fn novel_bottom_hud(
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
            let pill = view()
                .test_id("novel-hud-bottom")
                .pointer_events(PointerEvents::Auto)
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .rounded_full()
                .bg(move || reader_color("reader-overlay"))
                .style_when(is_glass_enabled, apply_reader_glass)
                .border_1()
                .border_color(move || reader_color("reader-overlay-border"))
                .shadow_lg()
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
                ));

            view()
                .absolute()
                .bottom(move || px(reader_safe_insets().bottom + 14.0))
                .left_0()
                .right_0()
                .pl(move || px(reader_safe_insets().bottom_corner_horizontal().0))
                .pr(move || px(reader_safe_insets().bottom_corner_horizontal().1))
                .items_center()
                .z_index(20)
                .pointer_events(PointerEvents::BoxNone)
                .child(bind_reader_overlay_entrance(pill, OVERLAY_SHIFT_PT))
        },
    )
}

pub(super) fn illustration_lightbox(
    host: NovelReaderHost,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    when(
        move || lightbox_src.get().is_some(),
        move || {
            let h_img = host.clone();
            let overlay = view()
                .test_id("novel-lightbox")
                .absolute()
                .inset_0()
                .z_index(30)
                .bg(move || reader_dark(color("scrim")))
                .items_center()
                .justify_center()
                .p_6()
                .gap_3()
                .on_press(move || lightbox_src.set(None))
                .child(dynamic(move || {
                    if let Some(src) = lightbox_src.get()
                        && let Some(img) = (h_img.image_src_for)(&src)
                    {
                        return image(img)
                            .max_w(relative(0.92))
                            .max_h(relative(0.86))
                            .object_fit(ResizeMode::Contain)
                            .into_element();
                    }
                    view().into_element()
                }))
                .child(
                    text(move || tr("NovelTapToClose"))
                        .text_xs()
                        .text_color(move || reader_color("reader-overlay-muted")),
                );
            bind_reader_overlay_entrance(overlay, 0.0)
        },
    )
}
