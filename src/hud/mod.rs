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
    effective_glass, is_glass_enabled, is_reduced_motion,
};
use bento::shell::{effective_safe_insets, is_mobile_platform};
use bento::ui::{color, radius, styled_popover};
use nsh_base::{PopoverEvent, SheetEvent, sheet as base_sheet, theme, tooltip};
use nsh_core::GlassEffect;
use nsh_core::element::{ImageSrc, IntoTooltip, StyleRefinement};
use nsh_core::prelude::*;

use crate::i18n::tr;
use crate::models::{ReaderOrientationLock, reader_orientation_lock, set_reader_orientation_lock};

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
    let op_ef = opacity;
    let y_ef = offset_y;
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

/// Popover preconfigured with reader offset, margin, press-outside close, and reactive `is_reduced_motion()`.
pub fn reader_styled_popover() -> nsh_base::PopoverElement {
    styled_popover()
        .close_on_press_outside(true)
        .offset(px(6.0))
        .margin(px(8.0))
        .popup_starting_style(overlay_fade_scale_endpoint)
        .popup_ending_style(overlay_fade_scale_endpoint)
}

/// Applies Android 13+/Apple interactive glass surface effect when [`is_glass_enabled()`] is active.
pub(crate) fn apply_reader_glass(s: StyleRefinement) -> StyleRefinement {
    s.glass_effect(effective_glass(GlassEffect::Regular.interactive()))
}

/// Adaptive reader overlay: anchored [`reader_styled_popover`] on desktop, or a dark-themed
/// native `nsh_base::sheet()` bottom drawer with drag handle, predictive back, and swipe
/// dismissal on mobile (`PLAN-002` / `PLAN-003`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn reader_adaptive_popover_or_sheet<T, B>(
    open: impl Fn() -> bool + Clone + 'static,
    on_open_change: impl Fn(bool) + Clone + 'static,
    title: impl IntoReactive<SharedString>,
    placement: Placement,
    align: Align,
    offset_pt: f32,
    popup_width: f32,
    max_height_fraction: f32,
    trigger: T,
    build_body: impl FnOnce() -> B + 'static,
) -> impl IntoElement
where
    T: IntoElement + 'static,
    B: IntoElement + 'static,
{
    if is_mobile_platform() {
        let title_rx = title.into_reactive();
        let title_a11y = title_rx.clone().map(Some);
        let max_frac = max_height_fraction.clamp(0.4, 0.92);
        view()
            .window_drag(false)
            .child(trigger)
            .child(
                base_sheet()
                    .open(move || Some(open()))
                    .on_open_change(move |ev: &SheetEvent| {
                        if let SheetEvent::OpenChange(next, _) = ev {
                            on_open_change(*next);
                        }
                    })
                    .side(Placement::Bottom)
                    .close_on_escape(true)
                    .close_on_backdrop_press(true)
                    .close_on_swipe(true)
                    .grabber(true)
                    .grabber_style(|s| {
                        s.w(px(36.0))
                            .h(px(4.0))
                            .mt_2p5()
                            .mb_1()
                            .self_center()
                            .rounded_full()
                            .bg(move || reader_color("reader-overlay-muted").opacity(0.4))
                    })
                    .accessibility_label(title_a11y)
                    .backdrop_style(|s| s.bg(move || reader_dark(color("scrim"))))
                    .popup_style(move |s| {
                        let insets = effective_safe_insets();
                        let (pad_l, pad_r) = insets.horizontal_safe_margin(16.0);
                        let pad_b = insets.bottom + 16.0;
                        s.w_full()
                            .max_w(px(560.0))
                            .mx(auto())
                            .max_h(relative(max_frac))
                            .rounded_t(px(22.0))
                            .border_t_1()
                            .border_l_1()
                            .border_r_1()
                            .border_color(move || reader_color("reader-overlay-border"))
                            .bg(move || reader_color("reader-overlay"))
                            .text_color(move || reader_color("reader-overlay-foreground"))
                            .style_when(is_glass_enabled, apply_reader_glass)
                            .shadow_lg()
                            .pl(px(pad_l))
                            .pr(px(pad_r))
                            .pb(px(pad_b))
                    })
                    .child(
                        view()
                            .w_full()
                            .min_h(px(0.0))
                            .gap_2()
                            .pt_1()
                            .child(
                                text(title_rx)
                                    .role(AccessibilityRole::Header)
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .px_1()
                                    .text_color(move || reader_color("reader-overlay-foreground")),
                            )
                            .child(
                                view()
                                    .h(px(1.0))
                                    .w_full()
                                    .bg(move || reader_color("reader-overlay-border")),
                            )
                            .child(build_body()),
                    ),
            )
            .into_element()
    } else {
        reader_styled_popover()
            .open(move || Some(open()))
            .on_open_change(move |e: &PopoverEvent| {
                if let PopoverEvent::OpenChange(next, _) = e {
                    on_open_change(*next);
                }
            })
            .placement(placement)
            .align(align)
            .offset(px(offset_pt))
            .popup_style(move |s| {
                reader_popover_surface(s)
                    .w(px(popup_width))
                    .p_3()
                    .style_when(is_glass_enabled, apply_reader_glass)
            })
            .trigger(trigger)
            .child(build_body())
            .into_element()
    }
}

/// Shared 3-way mobile screen orientation lock segmented selector (`Auto` / `Portrait` / `Landscape`).
pub(crate) fn reader_orientation_picker() -> impl IntoElement {
    let item = |target: ReaderOrientationLock, key: &'static str| {
        reader_segmented_item(
            move || reader_orientation_lock() == target,
            move || tr(key),
            move || set_reader_orientation_lock(target),
        )
    };
    reader_segmented_group()
        .child(item(ReaderOrientationLock::System, "OrientationSystem"))
        .child(item(ReaderOrientationLock::Portrait, "OrientationPortrait"))
        .child(item(
            ReaderOrientationLock::Landscape,
            "OrientationLandscape",
        ))
}
