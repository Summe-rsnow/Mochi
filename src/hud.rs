//! Shared dark-overlay HUD primitives for immersive manga and novel readers.

use std::rc::Rc;
use std::time::Duration;

use bento::system_status::{read_system_status, SystemStatusSnapshot};

use bento::bento_locale;
use bento::ui::{color, icons, radius, styled_popover, MOTION_FAST_MS, MOTION_INSTANT_MS};
use nsh_base::{button, switch, theme, tooltip, PopoverEvent};
use nsh_core::desktop::{WindowControl, WindowMode};
use nsh_core::element::desktop::WindowRef;
use nsh_core::element::{ImageSrc, IntoTooltip, StyleRefinement};
use nsh_core::prelude::*;

use crate::i18n::{pages_count, tr};
use crate::models::ReaderChapterInfo;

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
    let is_mobile = bento::shell::is_mobile_platform();
    let btn_sz = if is_mobile { 44.0 } else { 32.0 };
    let icon_sz = if is_mobile { 18.0 } else { 16.0 };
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
            .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
            .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
            .focus_visible(reader_focus_ring)
            .disabled_style(|s| s.opacity(0.35))
            .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
            .child(reader_svg_icon(markup, icon_sz, move || {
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
                s.bg(move || theme().destructive)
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
/// Hidden automatically on mobile platforms (Android / iOS).
pub fn reader_window_controls(win: WindowRef) -> impl IntoElement {
    when(
        || !bento::shell::is_mobile_platform(),
        move || {
            let win_min = win.clone();
            let win_max_state = win.clone();
            let win_max_label = win.clone();
            let win_max_tip = win.clone();
            let win_max_btn = win.clone();
            let win_close = win.clone();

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
        },
    )
}

const BOLT_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>"#;

/// Slim bottom status bar displayed when the reader HUD is hidden.
///
/// Shows chapter/page progress on the left and local wall-clock time plus
/// optional battery percentage (automatically hidden on battery-less desktops)
/// on the right.
pub fn reader_status_bar(
    is_active: Rc<dyn Fn() -> bool>,
    visible: Rc<dyn Fn() -> bool>,
    left_text: Rc<dyn Fn() -> String>,
    text_color: Rc<dyn Fn() -> AdaptiveColor>,
) -> impl IntoElement {
    let status = signal(read_system_status());

    let active_chk = is_active.clone();
    let vis_chk = visible.clone();
    let polling_active = computed(move || active_chk() && vis_chk());
    let poll_gen: Rc<std::cell::Cell<u64>> = Rc::new(std::cell::Cell::new(0));
    effect(move || {
        let my_gen = poll_gen.get().wrapping_add(1);
        poll_gen.set(my_gen);
        if !polling_active.get() {
            return;
        }
        status.set(read_system_status());
        let gen_loop = Rc::clone(&poll_gen);
        spawn(async move {
            loop {
                timer(Duration::from_secs(30)).await;
                if gen_loop.get() != my_gen || !polling_active.get_untracked() {
                    break;
                }
                let next: SystemStatusSnapshot = read_system_status();
                status.set(next);
            }
        });
    });

    let is_mobile = bento::shell::is_mobile_platform();
    when(move || visible(), move || {
        let lt = left_text.clone();
        let tc1 = text_color.clone();
        let tc2 = text_color.clone();
        let tc_border = text_color.clone();
        let tc_fill = text_color.clone();
        let tc_cap = text_color.clone();
        let tc_pct = text_color.clone();
        view()
            .test_id("reader-status-bar")
            .absolute()
            .bottom(move || {
                let insets = bento::shell::effective_safe_insets();
                if is_mobile {
                    px(insets.bottom)
                } else {
                    px(0.0)
                }
            })
            .left_0()
            .right_0()
            .h(px(24.0))
            .pl(move || {
                let insets = bento::shell::effective_safe_insets();
                if is_mobile {
                    px(insets.bottom_corner_horizontal().0.max(28.0))
                } else {
                    px(12.0)
                }
            })
            .pr(move || {
                let insets = bento::shell::effective_safe_insets();
                if is_mobile {
                    px(insets.bottom_corner_horizontal().1.max(28.0))
                } else {
                    px(12.0)
                }
            })
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .z_index(10)
            .pointer_events(PointerEvents::None)
            .child(
                text(move || lt())
                    .flex_1()
                    .min_w(px(0.0))
                    .text_xs()
                    .tabular_nums()
                    .number_of_lines(1)
                    .text_color(move || tc1()),
            )
            .child(
                view()
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || status.get().time_hhmm)
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || tc2()),
                    )
                    .child(when(
                        move || status.get().battery.is_some(),
                        move || {
                            let tc_b = tc_border.clone();
                            let tc_f = tc_fill.clone();
                            let tc_c = tc_cap.clone();
                            let tc_p = tc_pct.clone();
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    // Drawn vector battery icon (shell + proportional fill + terminal cap)
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .child(
                                            view()
                                                .w(px(20.0))
                                                .h(px(10.0))
                                                .rounded(px(2.5))
                                                .border_1()
                                                .border_color(move || tc_b())
                                                .p(px(1.5))
                                                .flex_row()
                                                .items_center()
                                                .child(
                                                    view()
                                                        .h_full()
                                                        .rounded(px(1.0))
                                                        .w(move || {
                                                            let pct = status
                                                                .get()
                                                                .battery
                                                                .map(|b| b.percent)
                                                                .unwrap_or(0)
                                                                .min(100)
                                                                as f32;
                                                            let inner = 15.0 * pct / 100.0;
                                                            px(if pct > 0.0 {
                                                                inner.max(1.5)
                                                            } else {
                                                                0.0
                                                            })
                                                        })
                                                        .bg(move || match status.get().battery {
                                                            Some(b) if b.charging => {
                                                                reader_color("success")
                                                            }
                                                            Some(b) if b.percent <= 15 => {
                                                                theme().destructive
                                                            }
                                                            _ => tc_f(),
                                                        }),
                                                ),
                                        )
                                        .child(
                                            view()
                                                .w(px(1.5))
                                                .h(px(4.5))
                                                .rounded_r(px(1.0))
                                                .bg(move || tc_c()),
                                        ),
                                )
                                .child(when(
                                    move || {
                                        status
                                            .get()
                                            .battery
                                            .is_some_and(|b| b.charging)
                                    },
                                    move || {
                                        reader_svg_icon(BOLT_ICON, 11.0, move || {
                                            reader_color("success")
                                        })
                                    },
                                ))
                                .child(
                                    text(move || {
                                        status
                                            .get()
                                            .battery
                                            .map(|b| format!("{}%", b.percent))
                                            .unwrap_or_default()
                                    })
                                    .text_xs()
                                    .tabular_nums()
                                    .text_color(move || tc_p()),
                                )
                        },
                    )),
            )
    })
}

/// Unified chapter / volume selector popover shared by both manga and novel readers.
pub fn reader_chapter_picker(
    chapters: Rc<dyn Fn() -> Vec<ReaderChapterInfo>>,
    chapter_index: Rc<dyn Fn() -> usize>,
    current_chapter_name: Rc<dyn Fn() -> String>,
    open: Rc<dyn Fn() -> bool>,
    set_open: Rc<dyn Fn(bool)>,
    on_select: Rc<dyn Fn(usize, String)>,
) -> impl IntoElement {
    let trigger_h = if bento::shell::is_mobile_platform() { 40.0 } else { 30.0 };
    let trigger = button()
        .accessibility_label(move || Some(tr("ReaderChapters")))
        .h(px(trigger_h))
        .max_w(px(320.0))
        .px_3()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(radius)
        .border_1()
        .border_color(move || reader_color("reader-overlay-border"))
        .hover(|s| s.bg(move || reader_color("reader-overlay-border")))
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
        .focus_visible(reader_focus_ring)
        .child(
            text(move || {
                let name = current_chapter_name();
                if name.is_empty() {
                    tr("ReaderChapters").to_string()
                } else {
                    name
                }
            })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .number_of_lines(1)
            .text_color(move || reader_color("reader-overlay-foreground")),
        )
        .child(reader_svg_icon(icons::CHEVRON_DOWN, 13.0, move || {
            reader_color("reader-overlay-muted")
        }));

    let idx_item = Rc::clone(&chapter_index);
    let idx_init = Rc::clone(&chapter_index);
    let idx_layout = Rc::clone(&chapter_index);
    let sel_item = Rc::clone(&on_select);
    let set_open_item = Rc::clone(&set_open);
    let chs_memo = computed(move || (chapters)());
    let list_ref = element_ref();
    let scrolled_for_open = Rc::new(std::cell::Cell::new(false));

    {
        let open_ef = Rc::clone(&open);
        let idx_ef = Rc::clone(&chapter_index);
        let list_ef = list_ref.clone();
        let flag_ef = Rc::clone(&scrolled_for_open);
        effect(move || {
            if open_ef() {
                flag_ef.set(false);
                let target = untracked(|| {
                    let len = chs_memo.get_untracked().len();
                    if len == 0 {
                        0
                    } else {
                        (idx_ef)().min(len - 1)
                    }
                });
                let lr = list_ef.clone();
                let flag_async = Rc::clone(&flag_ef);
                lr.scroll_to_index(target as u32, percentage(0.5), px(0.0), false);
                spawn(async move {
                    timer(Duration::from_millis(32)).await;
                    lr.scroll_to_index(target as u32, percentage(0.5), px(0.0), false);
                    flag_async.set(true);
                });
            } else {
                flag_ef.set(false);
            }
        });
    }

    let list_layout = list_ref.clone();
    let flag_layout = Rc::clone(&scrolled_for_open);

    view().window_drag(false).child(
        reader_styled_popover()
            .open(move || Some(open()))
            .on_open_change(move |e: &PopoverEvent| {
                if let PopoverEvent::OpenChange(is_open, _) = e {
                    set_open(*is_open);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::Center)
            .popup_style(|s| {
                s.w(px(280.0))
                    .p_2()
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
                    .test_id("reader-chapter-picker-popup")
                    .gap_2()
                    .child(
                        text(move || tr("ReaderChapters"))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .px_1()
                            .text_color(move || reader_color("reader-overlay-muted")),
                    )
                    .child(
                        virtual_list(
                            move || chs_memo.get().len(),
                            move |at| {
                                let idx_fn = Rc::clone(&idx_item);
                                let sel_fn = Rc::clone(&sel_item);
                                let close_fn = Rc::clone(&set_open_item);
                                let is_active = move || at.index() == idx_fn();
                                let is_active2 = is_active.clone();
                                let is_active3 = is_active.clone();
                                let is_active4 = is_active.clone();
                                let is_active5 = is_active.clone();
                                view()
                                    .w_full()
                                    .py(px(2.0))
                                    .child(
                                        button()
                                            .on_press(move || {
                                                let i = at.index();
                                                let id = untracked(|| {
                                                    chs_memo
                                                        .get_untracked()
                                                        .get(i)
                                                        .map(|c| c.id.clone())
                                                        .unwrap_or_default()
                                                });
                                                close_fn(false);
                                                sel_fn(i, id);
                                            })
                                            .selected(is_active)
                                            .accessibility_label(move || {
                                                chs_memo
                                                    .get()
                                                    .get(at.index())
                                                    .map(|c| SharedString::from(c.name.clone()))
                                            })
                                            .w_full()
                                            .min_h(px(32.0))
                                            .px_2p5()
                                            .py_1p5()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .rounded(px(6.0))
                                            .style_when(is_active2, |s| {
                                                s.bg(move || reader_dark(theme().primary))
                                            })
                                            .hover(move |s| {
                                                let is_active3 = is_active3.clone();
                                                s.bg(move || {
                                                    if is_active3() {
                                                        reader_dark(theme().primary)
                                                    } else {
                                                        reader_color("reader-overlay-border")
                                                    }
                                                })
                                            })
                                            .focus_visible(reader_focus_ring)
                                            .child(
                                                text(move || {
                                                    chs_memo
                                                        .get()
                                                        .get(at.index())
                                                        .map(|c| c.name.clone())
                                                        .unwrap_or_default()
                                                })
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .number_of_lines(1)
                                                .text_xs()
                                                .text_color(move || {
                                                    if is_active4() {
                                                        reader_dark(theme().primary_foreground)
                                                    } else {
                                                        reader_color("reader-overlay-foreground")
                                                    }
                                                }),
                                            )
                                            .child(when(
                                                move || {
                                                    chs_memo
                                                        .get()
                                                        .get(at.index())
                                                        .is_some_and(|c| c.page_count.is_some())
                                                },
                                                move || {
                                                    let is_active5 = is_active5.clone();
                                                    text(move || {
                                                        let cnt = chs_memo
                                                            .get()
                                                            .get(at.index())
                                                            .and_then(|c| c.page_count)
                                                            .unwrap_or(0);
                                                        pages_count(bento_locale(), cnt)
                                                    })
                                                    .text_xs()
                                                    .tabular_nums()
                                                    .text_color(move || {
                                                        if is_active5() {
                                                            reader_dark(theme().primary_foreground)
                                                        } else {
                                                            reader_color("reader-overlay-muted")
                                                        }
                                                    })
                                                },
                                            )),
                                    )
                            },
                        )
                        .keys(move || {
                            chs_memo
                                .get()
                                .into_iter()
                                .map(|c| c.id)
                                .collect::<Vec<_>>()
                        })
                        .estimated_item_size(px(36.0))
                        .initial_scroll_index(untracked(|| {
                            let len = chs_memo.get_untracked().len();
                            if len == 0 {
                                0
                            } else {
                                (idx_init)().min(len - 1)
                            }
                        }))
                        .element_ref(&list_ref)
                        .on_layout(move |b: &Bounds<Points>| {
                            if b.size.height.0 > 0.0 && !flag_layout.replace(true) {
                                let len = chs_memo.get_untracked().len();
                                if len > 0 {
                                    let target = untracked(|| (idx_layout)().min(len - 1));
                                    list_layout.scroll_to_index(
                                        target as u32,
                                        percentage(0.5),
                                        px(0.0),
                                        false,
                                    );
                                }
                            }
                        })
                        .w_full()
                        .h(move || px(((chs_memo.get().len() as f32) * 36.0).clamp(40.0, 320.0))),
                    ),
            ),
    )
}
