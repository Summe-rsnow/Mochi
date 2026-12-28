//! Shared interactive controls and floating top-bar chrome for reader HUDs.

use std::rc::Rc;

use bento::motion::{
    MotionToken, OVERLAY_SHIFT_PT, PRESS_ICON_SCALE, PRESS_SCALE, effective_duration_for,
    effective_scale, is_glass_enabled,
};
use bento::shell::{
    effective_safe_insets, is_mobile_platform, is_window_fullscreen, set_window_fullscreen,
    toggle_window_fullscreen,
};
use bento::ui::{icons, radius};
use nsh_base::{button, switch, theme};
use nsh_core::element::desktop::{WindowRef, title_bar};
use nsh_core::element::{AnyElement, ImageSrc, StyleRefinement};
use nsh_core::prelude::*;

use crate::i18n::tr;

use super::{
    apply_reader_glass, bind_reader_overlay_entrance, reader_color, reader_dark, reader_focus_ring,
    reader_hint_tooltip, reader_svg_icon, reader_window_controls,
};

fn reader_segmented_group_base() -> View {
    view()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(radius)
        .border_1()
        .border_color(move || reader_color("reader-overlay-border"))
        .bg(move || reader_dark(theme().muted))
}

/// Segmented control container styled for dark reader popovers.
///
/// Defaults to hugging its children (`self_start` + `flex_shrink_0`) so it never
/// stretches with empty trailing space inside vertical flex columns.
pub fn reader_segmented_group() -> View {
    reader_segmented_group_base().self_start().flex_shrink_0()
}

/// Full-width segmented control container paired with [`reader_segmented_item_fill`].
pub fn reader_segmented_group_full() -> View {
    reader_segmented_group_base().w_full()
}

/// Segmented control item styled for dark reader popovers.
pub fn reader_segmented_item(
    active: impl Fn() -> bool + Clone + 'static,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    reader_segmented_item_inner(active, label, on_press, false)
}

/// Equal-width segmented control item that expands to fill a full-width `reader_segmented_group().w_full()`.
pub fn reader_segmented_item_fill(
    active: impl Fn() -> bool + Clone + 'static,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    reader_segmented_item_inner(active, label, on_press, true)
}

fn reader_segmented_item_inner(
    active: impl Fn() -> bool + Clone + 'static,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
    fill: bool,
) -> impl IntoElement {
    let a1 = active.clone();
    let a2 = active.clone();
    let a3 = active.clone();
    let a4 = active;
    let item_h = if fill && is_mobile_platform() {
        34.0
    } else if fill {
        26.0
    } else {
        24.0
    };
    let mut btn = button()
        .on_press(on_press)
        .selected(a1)
        .h(px(item_h))
        .px(px(if fill { 6.0 } else { 9.0 }))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .style_when(a2, |s| s.bg(move || reader_dark(theme().accent)))
        .hover(move |s| {
            let a3 = a3.clone();
            s.bg(move || {
                if a3() {
                    reader_dark(theme().accent)
                } else {
                    reader_dark(theme().secondary)
                }
            })
        })
        .active(|s| s.scale(move || effective_scale(PRESS_SCALE)))
        .transition_transform()
        .duration(move || effective_duration_for(MotionToken::Press))
        .focus_visible(reader_focus_ring);
    btn = if fill {
        btn.flex_1().min_w(px(0.0))
    } else {
        btn.flex_shrink_0()
    };
    btn.child(
        text(label)
            .text_xs()
            .number_of_lines(1)
            .truncate()
            .style_with(move |s| {
                if a4() {
                    s.font_weight(FontWeight::MEDIUM)
                        .text_color(move || reader_dark(theme().accent_foreground))
                } else {
                    s.text_color(move || reader_color("reader-overlay-muted"))
                }
            }),
    )
}

/// Toggle switch styled for dark reader popovers.
pub fn reader_toggle_switch<M>(
    checked: impl Fn() -> bool + 'static,
    accessibility_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    switch()
        .checked(checked)
        .accessibility_label(accessibility_label)
        .on_change(move |next: &bool| on_change(*next))
        .focus_visible(reader_focus_ring)
        .h_8()
        .flex_row()
        .items_center()
        .gap_2()
        .track_style(|s: StyleRefinement| {
            s.w(px(36.0))
                .h(px(20.0))
                .rounded_full()
                .bg(move || reader_dark(theme().muted))
                .border_1()
                .border_color(move || reader_color("reader-overlay-border"))
                .px(px(2.0))
                .justify_center()
                .transition_colors()
                .duration(move || effective_duration_for(MotionToken::Selection))
                .checked(|c| {
                    c.bg(move || reader_dark(theme().primary))
                        .border_color(move || reader_dark(theme().primary))
                })
        })
        .thumb_style(|s: StyleRefinement| {
            s.size(px(14.0))
                .rounded_full()
                .bg(move || reader_color("reader-overlay-foreground"))
                .transition_transform()
                .duration(move || effective_duration_for(MotionToken::Selection))
                .checked(|c| {
                    c.translate_x(px(16.0))
                        .bg(move || reader_dark(theme().primary_foreground))
                })
        })
}

fn reader_icon_button_shell<M, L, T>(
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    tooltip_label: L,
    disabled: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
    icon: impl IntoElement,
) -> impl IntoElement
where
    L: Fn() -> T + 'static,
    T: Into<SharedString>,
{
    let is_mobile = is_mobile_platform();
    let btn_sz = if is_mobile { 48.0 } else { 32.0 };
    let tip = move || -> SharedString { tooltip_label().into() };
    let mut wrap = view().window_drag(false).flex_shrink_0();
    if !is_mobile {
        wrap = wrap.tooltip(reader_hint_tooltip(tip));
    }
    wrap.child(
        button()
            .on_press(on_press)
            .disabled(disabled)
            .accessibility_label(a11y_label)
            .w(px(btn_sz))
            .h(px(btn_sz))
            .items_center()
            .justify_center()
            .rounded(radius)
            .transition_transform()
            .duration(move || effective_duration_for(MotionToken::Press))
            .active(|s| s.scale(move || effective_scale(PRESS_ICON_SCALE)))
            .focus_visible(reader_focus_ring)
            .disabled_style(|s| s.opacity(0.35))
            .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
            .child(icon),
    )
}

/// Standard icon button (32×32 desktop, 48×48 mobile) with tooltip for reader HUD toolbars.
pub fn reader_icon_button<M, L, T>(
    markup: &'static str,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    tooltip_label: L,
    disabled: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement
where
    L: Fn() -> T + 'static,
    T: Into<SharedString>,
{
    let icon_sz = if is_mobile_platform() { 18.0 } else { 16.0 };
    reader_icon_button_shell(
        a11y_label,
        tooltip_label,
        disabled,
        on_press,
        reader_svg_icon(markup, icon_sz, move || {
            reader_color("reader-overlay-foreground")
        }),
    )
}

/// Standard icon button whose SVG markup reacts to state (e.g. fullscreen toggle).
pub fn reader_icon_button_reactive_icon<M, L, T>(
    markup: impl Fn() -> &'static str + 'static,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    tooltip_label: L,
    on_press: impl Fn() + 'static,
) -> impl IntoElement
where
    L: Fn() -> T + 'static,
    T: Into<SharedString>,
{
    let icon_sz = if is_mobile_platform() { 18.0 } else { 16.0 };
    reader_icon_button_shell(
        a11y_label,
        tooltip_label,
        || false,
        on_press,
        svg(move || ImageSrc::svg_markup(markup()))
            .size(px(icon_sz))
            .text_color(move || reader_color("reader-overlay-foreground")),
    )
}

/// Shared floating top bar chrome used by both the manga and novel readers.
#[allow(clippy::too_many_arguments)]
pub fn reader_top_bar(
    win: WindowRef,
    go_back: Rc<dyn Fn()>,
    has_prev_chapter: Rc<dyn Fn() -> bool>,
    prev_chapter: Rc<dyn Fn()>,
    has_next_chapter: Rc<dyn Fn() -> bool>,
    next_chapter: Rc<dyn Fn()>,
    chapter_count: Rc<dyn Fn() -> usize>,
    current_chapter_name: Rc<dyn Fn() -> String>,
    chapter_picker: Rc<dyn Fn() -> AnyElement>,
    settings_popover: impl IntoElement,
) -> impl IntoElement {
    let win_back = win.clone();
    let win_fs = win.clone();
    let win_fs_icon = win.clone();
    let win_fs_label = win.clone();
    let win_fs_tip = win.clone();
    let win_ctrl_vis = win.clone();
    let win_ctrl = win;

    let bar = view()
        .test_id("reader-hud-top")
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .z_index(20)
        .pt(move || px(effective_safe_insets().top + if is_mobile_platform() { 6.0 } else { 0.0 }))
        .pb(move || px(if is_mobile_platform() { 6.0 } else { 0.0 }))
        .h(move || {
            let min_bar_h = if is_mobile_platform() { 61.0 } else { 48.0 };
            px(effective_safe_insets().top + title_bar().top.0.max(min_bar_h))
        })
        .pl(move || px(title_bar().left.0.max(effective_safe_insets().left) + 12.0))
        .pr(move || px(title_bar().right.0.max(effective_safe_insets().right) + 12.0))
        .flex_row()
        .items_center()
        .gap_2()
        .bg(move || reader_color("reader-overlay"))
        .style_when(is_glass_enabled, apply_reader_glass)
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
                go_back();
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
                    move || !has_prev_chapter(),
                    move || prev_chapter(),
                ))
                .child(
                    when(move || chapter_count() > 1, move || chapter_picker()).otherwise(
                        move || {
                            let name_fn = Rc::clone(&current_chapter_name);
                            view().flex_shrink(1.0).min_w(px(0.0)).px_2().child(
                                text(move || name_fn())
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .number_of_lines(1)
                                    .truncate()
                                    .text_color(move || reader_color("reader-overlay-foreground")),
                            )
                        },
                    ),
                )
                .child(reader_icon_button(
                    icons::CHEVRONS_RIGHT,
                    move || Some(tr("ReaderNextChapter")),
                    move || tr("ReaderNextChapter"),
                    move || !has_next_chapter(),
                    move || next_chapter(),
                )),
        )
        .child(
            view()
                .window_drag(false)
                .flex_shrink_0()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(settings_popover)
                .child(when(
                    || !is_mobile_platform(),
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

    bind_reader_overlay_entrance(bar, -OVERLAY_SHIFT_PT)
}
