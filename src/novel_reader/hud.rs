//! Floating top/bottom HUD, typography & theme settings popover, chapter picker, and illustration lightbox.

use std::rc::Rc;

use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{color, icons, radius};
use nsh_base::{button, theme, PopoverEvent};
use nsh_core::element::desktop::{title_bar, WindowRef};
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::hud::{
    reader_chapter_picker, reader_color, reader_dark, reader_focus_ring, reader_hint_tooltip,
    reader_icon_button, reader_icon_button_reactive_icon, reader_segmented_group,
    reader_segmented_item, reader_styled_popover, reader_toggle_switch, reader_window_controls,
};
use crate::i18n::tr;
use crate::novel::{NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset};

use super::{reader_safe_insets, NovelReaderHost};

pub(super) fn novel_top_hud(win: WindowRef, host: NovelReaderHost) -> impl IntoElement {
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

pub(super) fn illustration_lightbox(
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