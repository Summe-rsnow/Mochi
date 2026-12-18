//! Shared reader domain models used by both local (`Mango`) and online (`Matcha`) readers.

use std::rc::Rc;

use nsh_core::prelude::*;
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

/// Screen orientation lock preference for mobile manga/novel reading (`PLAN-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReaderOrientationLock {
    #[default]
    System,
    Portrait,
    Landscape,
}

impl ReaderOrientationLock {
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }

    pub fn from_key(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "portrait" => Self::Portrait,
            "landscape" => Self::Landscape,
            _ => Self::System,
        }
    }

    /// Maps this lock setting into NSH 0.10.0 `NavPage::supported_orientations` orientations.
    pub fn supported_orientations(self) -> Vec<Orientation> {
        match self {
            Self::System => vec![Orientation::Portrait, Orientation::Landscape],
            Self::Portrait => vec![Orientation::Portrait],
            Self::Landscape => vec![Orientation::Landscape],
        }
    }
}

#[derive(Default, Clone, Copy)]
struct ReaderOrientationGlobal(ReaderOrientationLock);

/// Returns the active reactive [`ReaderOrientationLock`] for the current NSH surface
/// (`ReaderOrientationLock::System` outside an active surface).
pub fn reader_orientation_lock() -> ReaderOrientationLock {
    try_global::<ReaderOrientationGlobal>()
        .map(|s| s.get().0)
        .unwrap_or_default()
}

/// Updates the active reactive [`ReaderOrientationLock`] on the current NSH surface.
pub fn set_reader_orientation_lock(lock: ReaderOrientationLock) {
    if let Some(sig) = try_global::<ReaderOrientationGlobal>() {
        sig.set(ReaderOrientationGlobal(lock));
    }
}

/// Builds a reactive NSH `StatusBarSetting` synchronizing system status bar visibility and
/// foreground contrast with the reader's immersive HUD toggle and `is_reduced_motion()`.
pub fn reader_immersive_status_bar(
    hud_visible: bool,
    light_foreground: bool,
    reduced_motion: bool,
) -> nsh_core::StatusBarSetting {
    let fg = if light_foreground {
        nsh_core::StatusBarStyle::Light
    } else {
        nsh_core::StatusBarStyle::Dark
    };
    nsh_core::StatusBarSetting::default()
        .foreground(fg)
        .hidden(!hud_visible)
        .animated(!reduced_motion)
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

/// Callback prioritizing visible comic/novel page indices before background prefetch.
pub type PrioritizeVisibleCallback = Rc<dyn Fn(&[usize])>;

/// Optional §06 lifecycle & image-budget hooks for [`manga_reader_screen_with_hooks`]
/// and [`novel_reader_screen_with_hooks`].
///
/// Leaving all fields `None` (via `ReaderImageHooks::default()`) keeps host wiring
/// zero-overhead and backward-compatible with [`manga_reader_screen`] / [`novel_reader_screen`].
#[derive(Clone, Default)]
pub struct ReaderImageHooks {
    /// Invoked whenever the active chapter changes or the reader unmounts so host
    /// decode/fetch workers can cancel stale chapter work immediately.
    pub on_chapter_change: Option<Rc<dyn Fn(usize)>>,
    /// Invoked before prefetching so hosts can prioritize currently visible page indices.
    pub prioritize_visible: Option<PrioritizeVisibleCallback>,
    /// Invoked when background/inactive prefetch suppression toggles (`true` = paused).
    pub on_prefetch_paused: Option<Rc<dyn Fn(bool)>>,
    /// Invoked when transitioning to `Lifecycle::Background` or deactivating so hosts
    /// can trim decoded/encoded cache budgets without discarding active disk artifacts.
    pub on_background_trim: Option<Rc<dyn Fn()>>,
    /// Optional external source for initial/reactive screen orientation lock (`System`/`Portrait`/`Landscape`).
    pub orientation_lock: Option<Rc<dyn Fn() -> ReaderOrientationLock>>,
    /// Invoked when the user switches screen orientation lock from quick settings.
    pub on_orientation_lock_change: Option<Rc<dyn Fn(ReaderOrientationLock)>>,
}
