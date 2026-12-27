//! Virtualized chapter / volume picker popover shared by manga and novel readers.

use std::rc::Rc;
use std::time::Duration;

use bento::bento_locale;
use bento::motion::{MotionToken, PRESS_SCALE, effective_duration_for, effective_scale};
use bento::shell::{effective_safe_insets, is_mobile_platform};
use bento::ui::{bottom_sheet_horizontal_padding, icons, radius};
use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::i18n::{pages_count, tr};
use crate::models::ReaderChapterInfo;

use super::{
    reader_adaptive_popover_or_sheet_configured, reader_color, reader_dark, reader_focus_ring,
    reader_svg_icon,
};

/// Unified chapter / volume selector popover shared by both manga and novel readers.
pub fn reader_chapter_picker(
    chapters: Rc<dyn Fn() -> Vec<ReaderChapterInfo>>,
    chapter_index: Rc<dyn Fn() -> usize>,
    current_chapter_name: Rc<dyn Fn() -> String>,
    open: Rc<dyn Fn() -> bool>,
    set_open: Rc<dyn Fn(bool)>,
    on_select: Rc<dyn Fn(usize, String)>,
) -> impl IntoElement {
    let is_mobile = is_mobile_platform();
    let trigger_h = if is_mobile { 48.0 } else { 30.0 };
    let set_open_btn = Rc::clone(&set_open);
    let open_btn = Rc::clone(&open);
    let mut trigger = button()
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
        .duration(move || effective_duration_for(MotionToken::Press))
        .active(|s| s.scale(move || effective_scale(PRESS_SCALE)))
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
    if is_mobile {
        trigger = trigger.on_press(move || set_open_btn(!open_btn()));
    }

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
        let list_ef = list_ref;
        let flag_ef = Rc::clone(&scrolled_for_open);
        effect(move || {
            if open_ef() {
                flag_ef.set(false);
                let target = untracked(|| {
                    let len = chs_memo.with_untracked(Vec::len);
                    if len == 0 { 0 } else { (idx_ef)().min(len - 1) }
                });
                let lr = list_ef;
                let flag_async = Rc::clone(&flag_ef);
                lr.scroll_to_index(target as u32, percentage(0.5), px(0.0), false);
                let task = spawn(async move {
                    timer(Duration::from_millis(32)).await;
                    lr.scroll_to_index(target as u32, percentage(0.5), px(0.0), false);
                    flag_async.set(true);
                });
                cleanup(move || task.cancel());
            } else {
                flag_ef.set(false);
            }
        });
    }

    let list_layout = list_ref;
    let flag_layout = Rc::clone(&scrolled_for_open);
    let open_cb = Rc::clone(&open);
    let set_open_cb = Rc::clone(&set_open);
    let item_min_h = if is_mobile { 48.0 } else { 32.0 };

    reader_adaptive_popover_or_sheet_configured(
        move || open_cb(),
        move |is_open| set_open_cb(is_open),
        move || tr("ReaderChapters"),
        Placement::Bottom,
        Align::Center,
        6.0,
        280.0,
        0.72,
        true,
        false,
        trigger,
        move || {
            view()
                .test_id("reader-chapter-picker-popup")
                .gap_2()
                .child(when(
                    || !is_mobile_platform(),
                    || {
                        view().w_full().px_3().child(
                            text(move || tr("ReaderChapters"))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .px_1()
                                .text_color(move || reader_color("reader-overlay-muted")),
                        )
                    },
                ))
                .child(
                    list(
                        move || chs_memo.with(Vec::len),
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
                                .pl(move || {
                                    if is_mobile_platform() {
                                        px(bottom_sheet_horizontal_padding().0)
                                    } else {
                                        px(12.0)
                                    }
                                })
                                .pr(move || {
                                    if is_mobile_platform() {
                                        px(bottom_sheet_horizontal_padding().1)
                                    } else {
                                        px(12.0)
                                    }
                                })
                                .py(px(2.0))
                                .child(
                                    button()
                                        .on_press(move || {
                                            let i = at.index();
                                            let id = untracked(|| {
                                                chs_memo.with_untracked(|v| {
                                                    v.get(i)
                                                        .map(|c| c.id.clone())
                                                        .unwrap_or_default()
                                                })
                                            });
                                            close_fn(false);
                                            sel_fn(i, id);
                                        })
                                        .selected(is_active)
                                        .accessibility_label(move || {
                                            chs_memo.with(|v| {
                                                v.get(at.index())
                                                    .map(|c| SharedString::from(c.name.clone()))
                                            })
                                        })
                                        .w_full()
                                        .min_h(px(item_min_h))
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
                                                chs_memo.with(|v| {
                                                    v.get(at.index())
                                                        .map(|c| c.name.clone())
                                                        .unwrap_or_default()
                                                })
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
                                                chs_memo.with(|v| {
                                                    v.get(at.index())
                                                        .is_some_and(|c| c.page_count.is_some())
                                                })
                                            },
                                            move || {
                                                let is_active5 = is_active5.clone();
                                                text(move || {
                                                    let cnt = chs_memo.with(|v| {
                                                        v.get(at.index())
                                                            .and_then(|c| c.page_count)
                                                            .unwrap_or(0)
                                                    });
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
                        chs_memo.with(|v| v.iter().map(|c| c.id.clone()).collect::<Vec<_>>())
                    })
                    .bounces(false)
                    .deceleration(0.992)
                    .estimated_item_size(px(item_min_h + 4.0))
                    .initial_scroll_index(untracked(|| {
                        let len = chs_memo.with_untracked(Vec::len);
                        if len == 0 {
                            0
                        } else {
                            (idx_init)().min(len - 1)
                        }
                    }))
                    .element_ref(&list_ref)
                    .on_layout(move |b: &Bounds<Points>| {
                        if b.size.height.0 > 0.0 && !flag_layout.replace(true) {
                            let len = chs_memo.with_untracked(Vec::len);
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
                    .h(move || {
                        let content_h = (chs_memo.with(Vec::len) as f32) * (item_min_h + 4.0);
                        let cap = if is_mobile_platform() {
                            let win_h = window().height.0;
                            let insets = effective_safe_insets();
                            if win_h > 0.0 {
                                (win_h * 0.72 - 116.0 - insets.bottom).clamp(240.0, 520.0)
                            } else {
                                420.0
                            }
                        } else {
                            320.0
                        };
                        px(content_h.clamp(48.0, cap))
                    }),
                )
        },
    )
}
