//! Shared NSH 0.12.0 comic & novel reader engine and immersive reader UI.
//!
//! `mochi` sits between [`bento`] (universal desktop UI & shell) and reader
//! applications (`Mango` for local libraries, `Matcha` for online sources).

#[cfg(feature = "db")]
pub mod db_support;
pub mod detail;
pub mod hud;
pub mod i18n;
pub mod image_cache;
pub mod manga_reader;
pub mod models;
pub mod novel;
pub mod novel_reader;
pub mod paths;
pub mod reader_gestures;

pub use image_cache::{
    BoundedImageCache, ChapterRequestGate, ImageCacheStats, load_local_file_image_src,
    read_local_file_bytes,
};
pub use manga_reader::{MangaReaderHost, manga_reader_screen, manga_reader_screen_with_hooks};
pub use models::{
    FitMode, NovelReaderSettings, PageLayout, ReaderChapterInfo, ReaderImageHooks,
    ReaderOrientationLock, ReadingMode, reader_immersive_status_bar, reader_orientation_lock,
    set_reader_orientation_lock,
};
pub use novel::{
    NovelBlock, NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset,
    align_page_for_columns, convert_blocks, find_page_for_offset, paginate_blocks,
    paginate_blocks_with_margins, paginate_blocks_with_reserve,
};
pub use novel_reader::{
    NovelFlipBinder, NovelFlipCallback, NovelFlipHandle, NovelReaderHost, novel_reader_screen,
    novel_reader_screen_with_hooks,
};
