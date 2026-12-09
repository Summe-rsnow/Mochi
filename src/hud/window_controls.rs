//! Window caption controls and frameless reader chrome switcher.

use bento::ui::{icons, radius, MOTION_FAST_MS};
use nsh_base::{button, theme};
use nsh_core::desktop::{
    TitleBarOptions, TitleBarStyle, WindowAttributes, WindowControl, WindowFrame,
    WindowFrameStyle, WindowMode,
};
use nsh_core::element::desktop::WindowRef;
use nsh_core::prelude::*;

use crate::i18n::tr;

use super::{reader_color, reader_focus_ring, reader_hint_tooltip, reader_svg_icon};

/// Applies or restores frameless window chrome while inside a reader screen,
/// preserving normal-mode window bounds across frame transitions.
pub fn apply_frameless_reader_chrome(win: &WindowRef, in_reader: bool) {
    let prev_bounds = untracked(|| win.state())
        .filter(|st| st.mode == WindowMode::Normal && !st.minimized)
        .map(|st| st.bounds);

    let mut tb = TitleBarOptions::default();
    let mut attrs = WindowAttributes::default();
    if in_reader {
        tb.style = TitleBarStyle::Default;
        tb.height = None;
        attrs.frame = Some(WindowFrameStyle::None);
    } else {
        tb.style = TitleBarStyle::Hidden;
        tb.height = Some(px(48.0));
        attrs.frame = Some(WindowFrameStyle::Default);
    }
    attrs.title_bar = Some(tb);
    win.set(attrs);

    if let Some(b) = prev_bounds {
        win.set_bounds(WindowFrame {
            x: Some(b.origin.x),
            y: Some(b.origin.y),
            width: Some(b.size.width),
            height: Some(b.size.height),
            animated: None,
        });
    }
}

/// Reactively switches `win` between frameless reader chrome (when `is_reader()`
/// returns `true`) and standard hidden-titlebar desktop chrome.
pub fn bind_frameless_reader_chrome(win: WindowRef, is_reader: impl Fn() -> bool + 'static) {
    let reader_chrome_active = stored(false);
    effect(move || {
        let in_reader = is_reader();
        if in_reader == reader_chrome_active.get() {
            return;
        }
        reader_chrome_active.replace(in_reader);
        apply_frameless_reader_chrome(&win, in_reader);
    });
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
