//! Slim bottom status bar (progress, clock, and battery indicator) shown when HUD is hidden.

use std::rc::Rc;
use std::time::Duration;

use bento::system_status::{SystemStatusSnapshot, current_time_hhmm, read_system_status};
use bento::ui::icons;
use nsh_base::theme;
use nsh_core::platform::Lifecycle;
use nsh_core::prelude::*;

use super::{reader_color, reader_dark, reader_svg_icon};

const BOLT_ICON: &str = icons::BOLT_FILLED;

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
    let status = signal(SystemStatusSnapshot {
        time_hhmm: current_time_hhmm(),
        battery: None,
    });

    let active_chk = is_active.clone();
    let vis_chk = visible.clone();
    let polling_active =
        computed(move || active_chk() && vis_chk() && lifecycle() != Lifecycle::Background);
    let poll_gen: Rc<std::cell::Cell<u64>> = Rc::new(std::cell::Cell::new(0));
    effect(move || {
        let my_gen = poll_gen.get().wrapping_add(1);
        poll_gen.set(my_gen);
        if !polling_active.get() {
            return;
        }
        status.update(|s| s.time_hhmm = current_time_hhmm());
        let gen_loop = Rc::clone(&poll_gen);
        let task = spawn(async move {
            if let Ok(initial) = blocking(read_system_status).await {
                if gen_loop.get() != my_gen || !polling_active.get_untracked() {
                    return;
                }
                status.set(initial);
            }
            loop {
                timer(Duration::from_secs(30)).await;
                if gen_loop.get() != my_gen || !polling_active.get_untracked() {
                    break;
                }
                if let Ok(next) = blocking(read_system_status).await {
                    if gen_loop.get() != my_gen || !polling_active.get_untracked() {
                        break;
                    }
                    status.set(next);
                }
            }
        });
        cleanup(move || task.cancel());
    });

    let is_mobile = bento::shell::is_mobile_platform();
    when(
        move || visible(),
        move || {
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
                                                            .bg(move || {
                                                                match status.get().battery {
                                                                    Some(b) if b.charging => {
                                                                        reader_color("success")
                                                                    }
                                                                    Some(b) if b.percent <= 15 => {
                                                                        reader_dark(
                                                                            theme().destructive,
                                                                        )
                                                                    }
                                                                    _ => tc_f(),
                                                                }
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
                                        move || status.get().battery.is_some_and(|b| b.charging),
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
        },
    )
}
