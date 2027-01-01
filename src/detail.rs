//! Pure layout skeletons shared by reader Detail views (`Mango`, `Matcha`).
//!
//! Keeps business actions, metadata schemas, and `SharedElement` keys inside each app
//! while centralizing overflow-safe title rows, expandable brief/summary blocks, and
//! responsive cover + metadata hero layout.

use bento::motion::{MotionToken, trigger_layout_animation};
use bento::ui::{ButtonKind, TextRole, action_sm, text_color_role};
use nsh_core::prelude::*;

/// Character threshold above which [`expandable_brief_block`] displays an expand/collapse toggle.
pub const BRIEF_COLLAPSE_THRESHOLD_CHARS: usize = 72;

/// Returns `true` when `raw` should display an expand/collapse toggle in [`expandable_brief_block`].
pub fn is_long_brief(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.chars().count() > BRIEF_COLLAPSE_THRESHOLD_CHARS || trimmed.contains('\n')
}

/// Overflow-safe single-line detail title row with an optional trailing badge slot.
pub fn detail_title_row(
    title: impl IntoReactive<SharedString>,
    trailing: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .min_w(px(0.0))
                .flex_1()
                .overflow_hidden()
                .number_of_lines(1)
                .truncate()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || text_color_role(TextRole::Primary)),
        )
        .child(trailing)
}

/// Overflow-safe single-line author/subtitle line preventing long lists from pushing cards wide.
pub fn detail_author_line(authors: impl IntoReactive<SharedString>) -> impl IntoElement {
    text(authors)
        .w_full()
        .min_w(px(0.0))
        .number_of_lines(1)
        .truncate()
        .text_xs()
        .text_color(move || text_color_role(TextRole::Secondary))
}

/// Collapsible 3-line summary/brief block with `Layout` animation and localized toggle labels.
pub fn expandable_brief_block(
    brief_text: impl Fn() -> String + Copy + 'static,
    expand_label: impl Fn() -> SharedString + Copy + 'static,
    collapse_label: impl Fn() -> SharedString + Copy + 'static,
    small_text: bool,
) -> impl IntoElement {
    let expanded = signal(false);
    when(
        move || !brief_text().trim().is_empty(),
        move || {
            view()
                .w_full()
                .min_w(px(0.0))
                .gap_1()
                .child(dynamic(move || {
                    let body = text(brief_text)
                        .w_full()
                        .min_w(px(0.0))
                        .text_color(move || text_color_role(TextRole::Secondary));
                    let body = if small_text {
                        body.text_xs()
                    } else {
                        body.text_sm()
                    };
                    if expanded.get() {
                        body.into_element()
                    } else {
                        body.number_of_lines(3).into_element()
                    }
                }))
                .child(when(
                    move || is_long_brief(&brief_text()),
                    move || {
                        view()
                            .test_id("detail-brief-toggle")
                            .flex_row()
                            .justify_end()
                            .child(action_sm(
                                ButtonKind::Ghost,
                                move || {
                                    if expanded.get() {
                                        collapse_label()
                                    } else {
                                        expand_label()
                                    }
                                },
                                move || {
                                    trigger_layout_animation(MotionToken::Layout);
                                    expanded.update(|v| *v = !*v);
                                },
                            ))
                    },
                ))
        },
    )
}

/// Pure responsive hero layout shell placing `cover` above (compact) or beside (wide) `body`.
pub fn detail_hero_shell(
    compact: bool,
    cover: impl IntoElement,
    body: impl IntoElement,
) -> AnyElement {
    if compact {
        view()
            .w_full()
            .items_center()
            .gap_4()
            .child(cover)
            .child(view().w_full().min_w(px(0.0)).child(body))
            .into_element()
    } else {
        view()
            .w_full()
            .flex_row()
            .items_start()
            .gap_6()
            .child(cover)
            .child(view().flex_1().min_w(px(0.0)).child(body))
            .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_long_brief_checks_char_count_and_newlines() {
        assert!(!is_long_brief("Short description"));
        assert!(!is_long_brief(&"a".repeat(BRIEF_COLLAPSE_THRESHOLD_CHARS)));
        assert!(is_long_brief(
            &"a".repeat(BRIEF_COLLAPSE_THRESHOLD_CHARS + 1)
        ));
        assert!(is_long_brief("line1\nline2"));
    }
}
