//! Shared dark-overlay HUD primitives for immersive manga and novel readers.

pub mod chapter_picker;
pub mod controls;
pub mod status_bar;
pub mod window_controls;

pub use chapter_picker::*;
pub use controls::*;
pub use status_bar::*;
pub use window_controls::*;

use bento::motion::{
    MotionToken, OVERLAY_ENTER_MS, TOOLTIP_INTENT_DELAY_MS, effective_duration_for,
    is_reduced_motion,
};
use bento::ui::{color, radius, styled_popover};
use nsh_base::{theme, tooltip};
use nsh_core::element::{ImageSrc, IntoTooltip, StyleRefinement};
use nsh_core::prelude::*;

/// Forces an [`AdaptiveColor`] to always use its dark-mode variant so reader
/// canvases, overlays, and popovers stay dark regardless of the outer Light/Dark theme.
pub fn reader_dark(c: AdaptiveColor) -> AdaptiveColor {
    AdaptiveColor::from(c.dark)
}

/// Reads a named semantic token from `theme.json` and locks it to its dark variant
/// for immersive reader chrome.
pub fn reader_color(name: &'static str) -> AdaptiveColor {
    AdaptiveColor::from(color(name).dark)
}

/// Outward focus ring styled for dark reader overlays.
pub fn reader_focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0))
        .outline_color(move || reader_dark(theme().ring))
}

fn overlay_fade_scale_endpoint(s: StyleRefinement) -> StyleRefinement {
    s.opacity(move || {
        if is_reduced_motion() {
            1.0_f32
        } else {
            0.0_f32
        }
    })
    .scale(move || {
        if is_reduced_motion() {
            1.0_f32
        } else {
            0.96_f32
        }
    })
}

/// Compact dark-themed tooltip for reader HUD controls (`A04` 400ms intent delay + `O` fade).
pub fn reader_hint_tooltip(label: impl IntoReactive<SharedString>) -> impl IntoTooltip {
    tooltip()
        .delay(TOOLTIP_INTENT_DELAY_MS)
        .transition_all()
        .duration(move || effective_duration_for(MotionToken::OverlayExit))
        .starting_style(overlay_fade_scale_endpoint)
        .ending_style(overlay_fade_scale_endpoint)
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

/// Shared dark popover surface styling (`O` overlay duration with reactive reduced-motion).
pub(crate) fn reader_popover_surface(s: StyleRefinement) -> StyleRefinement {
    s.rounded(radius)
        .border_1()
        .border_color(move || reader_color("reader-overlay-border"))
        .bg(move || reader_color("reader-overlay"))
        .text_color(move || reader_color("reader-overlay-foreground"))
        .shadow_lg()
        .transition_all()
        .duration(move || effective_duration_for(MotionToken::OverlayExit))
}

/// Applies reactive Motion 2.0 `O` (`200ms` EaseOut opacity + subtle `shift_y` slide)
/// to an out-of-flow (`absolute`) reader overlay without shifting body layout.
pub(crate) fn bind_reader_overlay_entrance(el: View, shift_y: f32) -> View {
    let reduced = untracked(is_reduced_motion);
    let opacity = animated_value(if reduced { 1.0 } else { 0.0 });
    let offset_y = animated_value(if reduced { 0.0 } else { shift_y });
    let op_ef = opacity.clone();
    let y_ef = offset_y.clone();
    effect(move || {
        if is_reduced_motion() {
            op_ef.set(1.0);
            y_ef.set(0.0);
        } else {
            let _ = op_ef.timing(1.0, OVERLAY_ENTER_MS, Easing::EaseOut);
            if shift_y.abs() > 0.0 {
                let _ = y_ef.timing(0.0, OVERLAY_ENTER_MS, Easing::EaseOut);
            }
        }
    });
    let el = el.bind_opacity(&opacity);
    if shift_y.abs() > 0.0 {
        el.bind_translate_y(&offset_y)
    } else {
        el
    }
}

/// Popover preconfigured with reader offset, margin, and reactive `is_reduced_motion()` support.
pub fn reader_styled_popover() -> nsh_base::PopoverElement {
    styled_popover()
        .offset(px(6.0))
        .margin(px(8.0))
        .popup_starting_style(overlay_fade_scale_endpoint)
        .popup_ending_style(overlay_fade_scale_endpoint)
}
