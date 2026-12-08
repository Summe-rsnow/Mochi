//! Shared reader domain models used by both local (`Mango`) and online (`Matcha`) readers.

use serde::{Deserialize, Serialize};

use crate::novel::{NovelColumns, NovelPageMode, NovelThemePreset};

/// How comic pages scale within the reader viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FitMode {
    #[default]
    Width,
    Height,
    Best,
    Actual,
}

/// Primary comic reading presentation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReadingMode {
    #[default]
    Scroll,
    PageFlip,
}

/// Page spread layout in PageFlip mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PageLayout {
    #[default]
    Single,
    Double,
}

/// Lightweight chapter entry displayed in the reader's chapter picker popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderChapterInfo {
    /// Unique stable key for list reconciliation (e.g. file path or remote chapter id).
    pub id: String,
    /// Localized or raw chapter title.
    pub name: String,
    /// Optional page count shown on the right side of the comic chapter picker.
    pub page_count: Option<u32>,
}

/// Snapshot of typography and presentation settings consumed by the novel reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NovelReaderSettings {
    pub page_mode: NovelPageMode,
    pub theme: NovelThemePreset,
    pub font_size: u32,
    pub line_height_pct: u32,
    pub padding: u32,
    pub vertical_padding: u32,
    pub paragraph_spacing: u32,
    pub columns: NovelColumns,
    pub convert_sc: bool,
}

impl Default for NovelReaderSettings {
    fn default() -> Self {
        Self {
            page_mode: NovelPageMode::Slide,
            theme: NovelThemePreset::Sepia,
            font_size: 19,
            line_height_pct: 180,
            padding: 20,
            vertical_padding: 12,
            paragraph_spacing: 12,
            columns: NovelColumns::Single,
            convert_sc: false,
        }
    }
}
