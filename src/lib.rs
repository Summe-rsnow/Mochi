//! Shared NSH 0.9.0 comic & novel reader engine and immersive reader UI.
//!
//! `mochi` sits between [`bento`] (universal desktop UI & shell) and reader
//! applications (`Mango` for local libraries, `Matcha` for online sources).

pub mod hud;
pub mod i18n;
pub mod image_cache;
pub mod manga_reader;
pub mod models;
pub mod novel;
pub mod novel_reader;

pub use image_cache::{ChapterRequestGate, ImageCacheStats};
pub use manga_reader::{manga_reader_screen, manga_reader_screen_with_hooks, MangaReaderHost};
pub use models::{
    FitMode, NovelReaderSettings, PageLayout, ReaderChapterInfo, ReaderImageHooks, ReadingMode,
};
pub use novel::{
    align_page_for_columns, convert_blocks, find_page_for_offset, paginate_blocks,
    paginate_blocks_with_margins, paginate_blocks_with_reserve, NovelBlock, NovelColumns,
    NovelPageMode, NovelPageSlice, NovelThemePreset,
};
pub use novel_reader::{novel_reader_screen, novel_reader_screen_with_hooks, NovelReaderHost};
