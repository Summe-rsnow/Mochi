//! Shared dark-overlay HUD primitives for immersive manga and novel readers.

pub mod chapter_picker;
pub mod controls;
pub mod status_bar;
pub mod window_controls;

pub use chapter_picker::*;
pub use controls::*;
pub use status_bar::*;
pub use window_controls::*;

use bento::ui::{color, radius, styled_popover, MOTION_INSTANT_MS};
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

/// Popover preconfigured with reader offset, margin, and `reduce_motion()` support.
pub fn reader_styled_popover() -> nsh_base::PopoverElement {
    let p = styled_popover().offset(px(6.0)).margin(px(8.0));
    if reduce_motion() {
        p.popup_starting_style(|s| s).popup_ending_style(|s| s)
    } else {
        p
    }
}
