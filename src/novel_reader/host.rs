//! Host adapter and internal spread types for [`super::novel_reader_screen`].

use std::cell::RefCell;
use std::rc::Rc;

use bento::ui::color;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::AdaptiveColor;

use crate::models::{NovelReaderSettings, ReaderChapterInfo};
use crate::novel::{NovelBlock, NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset};

/// Host adapter connecting a local (`Mango`) or online (`Matcha`) store to [`super::novel_reader_screen`].
#[derive(Clone)]
pub struct NovelReaderHost {
    pub is_active: Rc<dyn Fn() -> bool>,
    pub loading: Rc<dyn Fn() -> bool>,
    pub error: Rc<dyn Fn() -> Option<String>>,
    pub blocks: Rc<dyn Fn() -> Vec<NovelBlock>>,
    pub char_offset: Rc<dyn Fn() -> usize>,
    pub set_char_offset: Rc<dyn Fn(usize)>,
    pub settings: Rc<dyn Fn() -> NovelReaderSettings>,
    pub set_page_mode: Rc<dyn Fn(NovelPageMode)>,
    pub set_theme: Rc<dyn Fn(NovelThemePreset)>,
    pub set_font_size: Rc<dyn Fn(u32)>,
    pub set_line_height_pct: Rc<dyn Fn(u32)>,
    pub set_padding: Rc<dyn Fn(u32)>,
    pub set_vertical_padding: Rc<dyn Fn(u32)>,
    pub set_paragraph_spacing: Rc<dyn Fn(u32)>,
    pub set_columns: Rc<dyn Fn(NovelColumns)>,
    pub set_convert_sc: Rc<dyn Fn(bool)>,
    pub show_status_bar: Rc<dyn Fn() -> bool>,
    pub set_show_status_bar: Rc<dyn Fn(bool)>,
    pub chapters: Rc<dyn Fn() -> Vec<ReaderChapterInfo>>,
    pub chapter_index: Rc<dyn Fn() -> usize>,
    /// Jumps to the previous chapter/volume at page 1 (used by top HUD toolbar controls).
    pub prev_chapter: Rc<dyn Fn()>,
    /// Jumps to the previous chapter/volume at its last page (used by manual backward page turns).
    /// Falls back to [`Self::prev_chapter`] when `None`.
    pub prev_chapter_at_end: Option<Rc<dyn Fn()>>,
    pub next_chapter: Rc<dyn Fn()>,
    pub select_chapter: Rc<dyn Fn(usize, String)>,
    pub hud_visible: Rc<dyn Fn() -> bool>,
    pub toggle_hud: Rc<dyn Fn()>,
    pub chapter_picker_open: Rc<dyn Fn() -> bool>,
    pub set_chapter_picker_open: Rc<dyn Fn(bool)>,
    pub quick_settings_open: Rc<dyn Fn() -> bool>,
    pub set_quick_settings_open: Rc<dyn Fn(bool)>,
    pub close_popovers: Rc<dyn Fn() -> bool>,
    pub go_back: Rc<dyn Fn()>,
    pub image_src_for: Rc<dyn Fn(&str) -> Option<ImageSrc>>,
    pub request_image: Rc<dyn Fn(&str)>,
    /// Optional hook receiving the active novel page-flip callback (`dir > 0` next, `dir < 0` prev)
    /// when mounted, and `None` on unmount/cleanup (so host shells like desktop keymaps can route
    /// page-turn shortcuts directly through the reader's animated flip handler).
    pub on_bind_flip: Option<NovelFlipBinder>,
}

/// Callback that steps the mounted novel reader by a signed page delta (`dir > 0` next, `dir < 0` prev).
pub type NovelFlipCallback = Rc<dyn Fn(i32)>;

/// Host binder receiving `Some(cb)` on reader mount and `None` on unmount/cleanup.
pub type NovelFlipBinder = Rc<dyn Fn(Option<NovelFlipCallback>)>;

thread_local! {
    static ACTIVE_NOVEL_FLIP: RefCell<Option<NovelFlipCallback>> = const { RefCell::new(None) };
}

/// Thread-local handle bridging the active mounted novel reader's animated page-flip
/// callback (`dir > 0` next, `dir < 0` prev) to host shells without duplicating slots.
pub struct NovelFlipHandle;

impl NovelFlipHandle {
    /// Installs or clears the active novel page-flip callback.
    pub fn bind(cb: Option<NovelFlipCallback>) {
        ACTIVE_NOVEL_FLIP.with(|slot| {
            *slot.borrow_mut() = cb;
        });
    }

    /// Returns a [`NovelFlipBinder`] suitable for [`NovelReaderHost::on_bind_flip`].
    pub fn binder() -> NovelFlipBinder {
        Rc::new(Self::bind)
    }

    /// Steps the active novel reader by a signed page delta (`dir > 0` next, `dir < 0` prev).
    pub fn step(delta: i32) {
        let cb = ACTIVE_NOVEL_FLIP.with(|slot| slot.borrow().clone());
        if let Some(cb) = cb {
            cb(delta);
        }
    }
}

impl NovelReaderHost {
    pub(super) fn bg(&self) -> AdaptiveColor {
        color((self.settings)().theme.bg_token())
    }

    pub(super) fn fg(&self) -> AdaptiveColor {
        color((self.settings)().theme.fg_token())
    }

    pub(super) fn muted(&self) -> AdaptiveColor {
        color((self.settings)().theme.muted_token())
    }

    pub(super) fn border(&self) -> AdaptiveColor {
        color((self.settings)().theme.border_token())
    }

    pub(super) fn go_prev_chapter_at_end(&self) {
        if let Some(f) = &self.prev_chapter_at_end {
            f();
        } else {
            (self.prev_chapter)();
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct SpreadSnapshot {
    pub(super) left: NovelPageSlice,
    pub(super) right: Option<NovelPageSlice>,
}

pub(super) fn reader_safe_insets() -> bento::shell::SafeInsets {
    bento::shell::effective_safe_insets()
}
