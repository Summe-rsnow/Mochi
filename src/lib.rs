//! Shared NSH 0.8.0 comic & novel reader engine and immersive reader UI.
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

pub use manga_reader::{manga_reader_screen, MangaReaderHost};
pub use models::{FitMode, NovelReaderSettings, PageLayout, ReaderChapterInfo, ReadingMode};
pub use novel::{
    align_page_for_columns, convert_blocks, find_page_for_offset, paginate_blocks,
    paginate_blocks_with_margins, NovelBlock, NovelColumns, NovelPageMode, NovelPageSlice,
    NovelThemePreset,
};
pub use novel_reader::{novel_reader_screen, NovelReaderHost};
