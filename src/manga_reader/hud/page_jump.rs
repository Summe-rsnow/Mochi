//! Page indicator pill trigger and page-jump input popover for the manga reader.

use bento::shell::is_mobile_platform;
use bento::ui::{icons, radius, MOTION_FAST_MS, MOTION_INSTANT_MS};
use nsh_base::{button, input, theme, PopoverEvent};
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::hud::{
    reader_color, reader_dark, reader_focus_ring, reader_hint_tooltip, reader_styled_popover,
    reader_svg_icon,
};
use crate::i18n::tr;

use super::super::MangaReaderHost;

pub(super) fn page_jump_popover(
    host: MangaReaderHost,
    image_count: Memo<usize>,
    page_jump_open: Signal<bool>,
    page_jump_draft: Signal<String>,
    scroll_list_ref: ElementRef,
) -> impl IntoElement {
    let list_submit = scroll_list_ref.clone();
    let list_confirm = scroll_list_ref;

    let h_ind = host.clone();
    let h_jump = host.clone();
    let h_ph = host;

    let is_mobile = is_mobile_platform();
    let trigger_h = if is_mobile { 44.0 } else { 28.0 };
    let confirm_sz = if is_mobile { 44.0 } else { 28.0 };
    let input_h = if is_mobile { 44.0 } else { 28.0 };

    let trigger = button()
        .test_id("reader-page-indicator")
        .disabled(move || image_count.get() == 0)
        .accessibility_label(move || Some(tr("ReaderJumpToPage")))
        .h(px(trigger_h))
        .min_w(px(if is_mobile { 44.0 } else { 0.0 }))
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
                let total = image_count.get();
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
        let total = image_count.get_untracked();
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

    let mut wrap = view();
    if !is_mobile {
        wrap = wrap.tooltip(reader_hint_tooltip(move || tr("ReaderJumpToPage")));
    }

    let mut confirm_wrap = view();
    if !is_mobile {
        confirm_wrap = confirm_wrap.tooltip(reader_hint_tooltip(move || tr("ReaderJumpConfirm")));
    }

    wrap.child(
        reader_styled_popover()
            .open(move || Some(page_jump_open.get()))
            .on_open_change(move |e: &PopoverEvent| {
                if let PopoverEvent::OpenChange(open, _) = e {
                    if *open && image_count.get_untracked() == 0 {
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
                                let total = image_count.get();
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
                            .h(px(input_h))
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
                        text(move || format!("/ {}", image_count.get()))
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || reader_color("reader-overlay-muted")),
                    )
                    .child(
                        confirm_wrap.child(
                            button()
                                .test_id("reader-page-jump-confirm")
                                .on_press(move || {
                                    jump_confirm(&list_confirm);
                                })
                                .accessibility_label(move || Some(tr("ReaderJumpConfirm")))
                                .w(px(confirm_sz))
                                .h(px(confirm_sz))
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
