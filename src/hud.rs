//! Shared dark-overlay HUD primitives for immersive manga and novel readers.

use bento::ui::{color, icons, radius, styled_popover, MOTION_FAST_MS, MOTION_INSTANT_MS};
use nsh_base::{button, switch, theme, tooltip};
use nsh_core::desktop::{WindowControl, WindowMode};
use nsh_core::element::desktop::WindowRef;
use nsh_core::element::{ImageSrc, IntoTooltip, StyleRefinement};
use nsh_core::prelude::*;

use crate::i18n::tr;

/// Locks any adaptive theme color to its dark-mode value so immersive reader
/// chrome always preserves its dark palette regardless of the outer app theme.
pub fn reader_dark(c: AdaptiveColor) -> AdaptiveColor {
    AdaptiveColor::from(c.dark)
}

/// Reads a named semantic token from `theme.json` locked to its dark variant.
pub fn reader_color(name: &'static str) -> AdaptiveColor {
    reader_dark(color(name))
}

/// Outward focus ring styled for dark reader overlays.
pub fn reader_focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0))
        .outline_color(move || reader_dark(theme().ring))
}

/// Compact dark-themed tooltip for reader HUD controls.
pub fn reader_hint_tooltip(label: impl IntoReactive<SharedString>) -> impl IntoTooltip {
    tooltip()
        .delay(250.0)
        .transition_all()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_INSTANT_MS })
        .starting_style(|s| s.opacity(0.0).scale(0.95))
        .ending_style(|s| s.opacity(0.0).scale(0.95))
        .child(
            view()
                .px_2()
                .py_1()
                .rounded(radius)
                .border_1()
                .border_color(move || reader_color("reader-overlay-border"))
                .bg(move || reader_dark(theme().popover))
                .shadow_sm()
                .child(
                    text(label)
                        .text_xs()
                        .text_color(move || reader_color("reader-overlay-foreground")),
                ),
        )
}

/// Segmented control container styled for dark reader popovers.
pub fn reader_segmented_group() -> View {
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

/// Segmented control item styled for dark reader popovers.
pub fn reader_segmented_item(
    active: impl Fn() -> bool + Clone + 'static,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let a1 = active.clone();
    let a2 = active.clone();
    let a3 = active.clone();
    let a4 = active;
    button()
        .on_press(on_press)
        .selected(a1)
        .h(px(24.0))
        .px(px(9.0))
        .flex_shrink_0()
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
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .focus_visible(reader_focus_ring)
        .child(text(label).text_xs().style_with(move |s| {
            if a4() {
                s.font_weight(FontWeight::MEDIUM)
                    .text_color(move || reader_dark(theme().accent_foreground))
            } else {
                s.text_color(move || reader_color("reader-overlay-muted"))
            }
        }))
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
                .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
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
                .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
                .checked(|c| {
                    c.translate_x(px(16.0))
                        .bg(move || reader_dark(theme().primary_foreground))
                })
        })
}

/// Renders a crisp SVG icon inside a dark reader HUD surface.
pub fn reader_svg_icon(
    markup: &'static str,
    size_pt: f32,
    color_fn: impl Fn() -> AdaptiveColor + 'static,
) -> impl IntoElement {
    svg(ImageSrc::svg_markup(markup))
        .size(px(size_pt))
        .text_color(color_fn)
}

/// Standard 32×32 icon button with tooltip for reader HUD toolbars.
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
    let tip = move || -> SharedString { tooltip_label().into() };
    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(reader_hint_tooltip(tip))
        .child(
            button()
                .on_press(on_press)
                .disabled(disabled)
                .accessibility_label(a11y_label)
                .w(px(32.0))
                .h(px(32.0))
                .items_center()
                .justify_center()
                .rounded(radius)
                .transition_transform()
                .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
                .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
                .focus_visible(reader_focus_ring)
                .disabled_style(|s| s.opacity(0.35))
                .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
                .child(reader_svg_icon(markup, 16.0, move || {
                    reader_color("reader-overlay-foreground")
                })),
        )
}

/// Standard 32×32 icon button whose SVG markup reacts to state (e.g. fullscreen toggle).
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
    let tip = move || -> SharedString { tooltip_label().into() };
    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(reader_hint_tooltip(tip))
        .child(
            button()
                .on_press(on_press)
                .accessibility_label(a11y_label)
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
                .child(
                    svg(move || ImageSrc::svg_markup(markup()))
                        .size(px(16.0))
                        .text_color(move || reader_color("reader-overlay-foreground")),
                ),
        )
}

/// Popover preconfigured with reader offset, margin, and `reduce_motion()` support.
pub fn reader_styled_popover() -> nsh_base::PopoverElement {
    let p = styled_popover().offset(px(6.0)).margin(px(8.0));
    if reduce_motion() {
        p.popup_starting_style(|s| s).popup_ending_style(|s| s)
    } else {
        p
    }
}

fn is_window_maximized(window: &WindowRef) -> bool {
    window
        .state()
        .is_some_and(|st| st.mode == WindowMode::Maximized)
}

fn reader_window_control_button<M, L, T>(
    test_id: &'static str,
    control: WindowControl,
    destructive_hover: bool,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    tooltip_label: L,
    win: WindowRef,
    glyph: impl IntoElement,
) -> impl IntoElement
where
    L: Fn() -> T + 'static,
    T: Into<SharedString>,
{
    let tip = move || -> SharedString { tooltip_label().into() };
    let inner = view()
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .window_control(control)
        .child(glyph);

    let btn = button()
        .test_id(test_id)
        .accessibility_label(a11y_label)
        .w(px(32.0))
        .h(px(32.0))
        .rounded(radius)
        .transition_all()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
        .focus_visible(reader_focus_ring)
        .hover(move |s| {
            if destructive_hover {
                s.bg(move || AdaptiveColor::from(theme().destructive.light))
            } else {
                s.bg(move || reader_color("reader-overlay-border"))
            }
        })
        .child(inner);

    #[cfg(target_os = "windows")]
    let btn = btn.on_press(move || match control {
        WindowControl::Minimize => win.minimize(),
        WindowControl::Maximize => {
            let maximized = untracked(|| is_window_maximized(&win));
            win.set_mode(if maximized {
                WindowMode::Normal
            } else {
                WindowMode::Maximized
            });
        }
        WindowControl::Close => win.close(),
    });
    #[cfg(not(target_os = "windows"))]
    let _ = win;

    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(reader_hint_tooltip(tip))
        .child(btn)
}

/// Top-right minimize/maximize/close window controls for the dark reader HUD.
pub fn reader_window_controls(win: WindowRef) -> impl IntoElement {
    let win_min = win.clone();
    let win_max_state = win.clone();
    let win_max_label = win.clone();
    let win_max_tip = win.clone();
    let win_max_btn = win.clone();
    let win_close = win;

    let min_glyph = view()
        .w(px(10.0))
        .h(px(1.5))
        .rounded_full()
        .bg(move || reader_color("reader-overlay-foreground"));

    let max_glyph = when(
        move || is_window_maximized(&win_max_state),
        || {
            view()
                .w(px(10.5))
                .h(px(10.5))
                .relative()
                .child(
                    view()
                        .absolute()
                        .top_0()
                        .right_0()
                        .w(px(7.5))
                        .h(px(7.5))
                        .rounded(px(1.5))
                        .border_1()
                        .border_color(move || reader_color("reader-overlay-foreground")),
                )
                .child(
                    view()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w(px(7.5))
                        .h(px(7.5))
                        .rounded(px(1.5))
                        .border_1()
                        .border_color(move || reader_color("reader-overlay-foreground"))
                        .bg(move || reader_color("reader-overlay")),
                )
        },
    )
    .otherwise(|| {
        view()
            .w(px(9.5))
            .h(px(9.5))
            .rounded(px(1.5))
            .border_1()
            .border_color(move || reader_color("reader-overlay-foreground"))
    });

    let close_glyph = reader_svg_icon(icons::CLOSE, 14.0, move || {
        reader_color("reader-overlay-foreground")
    });

    view()
        .test_id("reader-window-controls")
        .window_drag(false)
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            view()
                .w(px(1.0))
                .h(px(16.0))
                .mx_1()
                .bg(move || reader_color("reader-overlay-border")),
        )
        .child(reader_window_control_button(
            "reader-win-minimize",
            WindowControl::Minimize,
            false,
            move || Some(tr("ReaderWindowMinimize")),
            move || tr("ReaderWindowMinimize"),
            win_min,
            min_glyph,
        ))
        .child(reader_window_control_button(
            "reader-win-maximize",
            WindowControl::Maximize,
            false,
            move || {
                Some(if is_window_maximized(&win_max_label) {
                    tr("ReaderWindowRestore")
                } else {
                    tr("ReaderWindowMaximize")
                })
            },
            move || {
                if is_window_maximized(&win_max_tip) {
                    tr("ReaderWindowRestore")
                } else {
                    tr("ReaderWindowMaximize")
                }
            },
            win_max_btn,
            max_glyph,
        ))
        .child(reader_window_control_button(
            "reader-win-close",
            WindowControl::Close,
            true,
            move || Some(tr("ReaderWindowClose")),
            move || tr("ReaderWindowClose"),
            win_close,
            close_glyph,
        ))
}
