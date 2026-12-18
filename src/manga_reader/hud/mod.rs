//! Floating top bar, bottom pill, quick settings, chapter picker, and page-jump popovers.

mod page_jump;
mod quick_settings;

use std::rc::Rc;

use bento::motion::{OVERLAY_SHIFT_PT, is_glass_enabled, is_reduced_motion};
use bento::shell::is_mobile_platform;
use bento::ui::icons;
use nsh_core::element::desktop::WindowRef;
use nsh_core::prelude::*;

use crate::hud::{
    apply_reader_glass, bind_reader_overlay_entrance, reader_color, reader_icon_button,
    reader_top_bar,
};
use crate::i18n::tr;

use super::{MangaReaderHost, reader_safe_insets};
use page_jump::page_jump_popover;
use quick_settings::{chapter_picker_popover, quick_settings_popover};

pub(super) fn hud_top_bar(
    win: WindowRef,
    host: MangaReaderHost,
    chapter_count: Memo<usize>,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
) -> impl IntoElement {
    let h_picker = host.clone();
    reader_top_bar(
        win,
        Rc::clone(&host.go_back),
        Rc::clone(&host.has_prev_chapter),
        Rc::clone(&host.prev_chapter),
        Rc::clone(&host.has_next_chapter),
        Rc::clone(&host.next_chapter),
        Rc::new(move || chapter_count.get()),
        Rc::clone(&host.current_chapter_name),
        Rc::new(move || chapter_picker_popover(h_picker.clone()).into_element()),
        quick_settings_popover(host, zoom, pan),
    )
}

pub(super) fn hud_bottom_pill(
    host: MangaReaderHost,
    image_count: Memo<usize>,
    page_jump_open: Signal<bool>,
    page_jump_draft: Signal<String>,
    scroll_list_ref: ElementRef,
) -> impl IntoElement {
    let list_prev = scroll_list_ref.clone();
    let list_jump = scroll_list_ref.clone();
    let list_next = scroll_list_ref;

    let h_l_a11y = host.clone();
    let h_l_tip = host.clone();
    let h_l_go = host.clone();
    let h_jump = host.clone();
    let h_r_a11y = host.clone();
    let h_r_tip = host.clone();
    let h_r_go = host.clone();
    let h_save_page = host.clone();
    let h_save_cb = host.save_image;

    let pill_py = if is_mobile_platform() {
        px(2.0)
    } else {
        px(4.0)
    };

    let pill = view()
        .test_id("reader-hud-bottom")
        .pointer_events(PointerEvents::Auto)
        .flex_row()
        .items_center()
        .gap_2()
        .px_2p5()
        .py(pill_py)
        .rounded_full()
        .border_1()
        .border_color(move || reader_color("reader-overlay-border"))
        .bg(move || reader_color("reader-overlay"))
        .style_when(is_glass_enabled, apply_reader_glass)
        .shadow_lg()
        .child(reader_icon_button(
            icons::CHEVRON_LEFT,
            move || {
                Some(if !h_l_a11y.is_scroll() && (h_l_a11y.rtl)() {
                    tr("ReaderNext")
                } else {
                    tr("ReaderPrev")
                })
            },
            move || {
                if !h_l_tip.is_scroll() && (h_l_tip.rtl)() {
                    tr("ReaderNext")
                } else {
                    tr("ReaderPrev")
                }
            },
            move || image_count.get() == 0,
            move || {
                if h_l_go.is_scroll() {
                    let cur = untracked(|| (h_l_go.page)());
                    let target = cur.saturating_sub(1);
                    (h_l_go.set_page)(target);
                    list_prev.scroll_to_index(
                        target as u32,
                        percentage(0.0),
                        px(0.0),
                        !is_reduced_motion(),
                    );
                } else {
                    (h_l_go.prev_page)();
                }
            },
        ))
        .child(page_jump_popover(
            h_jump,
            image_count,
            page_jump_open,
            page_jump_draft,
            list_jump,
        ))
        .child(reader_icon_button(
            icons::CHEVRON_RIGHT,
            move || {
                Some(if !h_r_a11y.is_scroll() && (h_r_a11y.rtl)() {
                    tr("ReaderPrev")
                } else {
                    tr("ReaderNext")
                })
            },
            move || {
                if !h_r_tip.is_scroll() && (h_r_tip.rtl)() {
                    tr("ReaderPrev")
                } else {
                    tr("ReaderNext")
                }
            },
            move || image_count.get() == 0,
            move || {
                if h_r_go.is_scroll() {
                    let total = image_count.get_untracked();
                    if total == 0 {
                        return;
                    }
                    let cur = untracked(|| (h_r_go.page)());
                    let target = (cur + 1).min(total - 1);
                    (h_r_go.set_page)(target);
                    list_next.scroll_to_index(
                        target as u32,
                        percentage(0.0),
                        px(0.0),
                        !is_reduced_motion(),
                    );
                } else {
                    (h_r_go.next_page)();
                }
            },
        ))
        .child(when(
            {
                let has_save = h_save_cb.is_some();
                move || has_save
            },
            move || {
                let h_sp = h_save_page.clone();
                let cb = h_save_cb.clone();
                reader_icon_button(
                    icons::DOWNLOAD,
                    move || Some(tr("ReaderSaveImage")),
                    move || tr("ReaderSaveImage"),
                    move || image_count.get() == 0,
                    move || {
                        if let Some(save) = &cb {
                            save(untracked(|| (h_sp.page)()));
                        }
                    },
                )
            },
        ));

    let container = view()
        .absolute()
        .bottom(move || px(reader_safe_insets().bottom + 16.0))
        .left_0()
        .right_0()
        .pl(move || px(reader_safe_insets().bottom_corner_horizontal().0))
        .pr(move || px(reader_safe_insets().bottom_corner_horizontal().1))
        .items_center()
        .z_index(20)
        .pointer_events(PointerEvents::BoxNone);

    container.child(bind_reader_overlay_entrance(pill, OVERLAY_SHIFT_PT))
}
