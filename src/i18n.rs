//! Built-in bilingual (`zh-CN` / `en-US`) reader UI copy driven by `bento::i18n::bento_locale()`.

use bento::i18n::{bento_locale, BentoLocale};
use nsh_core::prelude::SharedString;

/// Reactively translates a reader UI copy key using the active [`BentoLocale`].
pub fn tr(key: &'static str) -> SharedString {
    SharedString::from(t(bento_locale(), key))
}

/// Translates a reader UI copy key for an explicit [`BentoLocale`].
pub fn t(locale: BentoLocale, key: &'static str) -> &'static str {
    match locale {
        BentoLocale::ZhCn => zh_cn(key),
        BentoLocale::EnUs => en_us(key),
    }
}

/// Formats a comic chapter page count badge (e.g. `"24 页"` / `"24 p"`).
pub fn pages_count(locale: BentoLocale, count: u32) -> String {
    match locale {
        BentoLocale::ZhCn => format!("{count} 页"),
        BentoLocale::EnUs => format!("{count} p"),
    }
}

fn zh_cn(key: &'static str) -> &'static str {
    match key {
        "ReaderBack" => "返回",
        "ReaderScroll" => "滚动",
        "ReaderPageFlip" => "翻页",
        "ReaderFitWidth" => "自适应宽度",
        "ReaderZoomIn" => "放大",
        "ReaderZoomOut" => "缩小",
        "ReaderNoImages" => "未找到图片",
        "ReaderFit" => "适配",
        "ReaderLayout" => "双页",
        "ReaderPrev" => "上一页",
        "ReaderNext" => "下一页",
        "ReaderPrevChapter" => "上一话",
        "ReaderNextChapter" => "下一话",
        "ReaderFullscreen" => "全屏",
        "ReaderExitFullscreen" => "退出全屏",
        "ReaderBackToolTip" => "返回 (Esc)",
        "ReaderModeToolTip" => "切换阅读模式",
        "ReaderLayoutToolTip" => "单页 / 双页",
        "ReaderFitToolTip" => "适配模式",
        "ReaderFullscreenToolTip" => "全屏 (F)",
        "ReaderSettings" => "阅读器设置",
        "ReaderChapters" => "章节目录",
        "ReaderEnd" => "已到末尾",
        "ReaderRTL" => "从右到左",
        "ReaderResetZoom" => "重置缩放",
        "ReaderJumpToPage" => "点击输入页码跳转",
        "ReaderJumpPageLabel" => "页码",
        "ReaderJumpConfirm" => "跳转",
        "ReaderJumpPlaceholder" => "页码",
        "ReaderWindowMinimize" => "最小化",
        "ReaderWindowMaximize" => "最大化",
        "ReaderWindowRestore" => "还原",
        "ReaderWindowClose" => "关闭窗口",
        "ReaderLoading" => "正在加载...",
        "ReaderSaveImage" => "保存图片",
        "ReaderStatusBar" => "底部状态栏",
        "ReaderPageGap" => "图片间隔",
        "ReaderPullNextChapter" => "继续上拉进入下一话",
        "ReaderReleaseNextChapter" => "松手进入下一话",
        "ReaderWheelNextChapter" => "继续向下滚动进入下一话",
        "ReaderPullPrevChapter" => "继续下拉进入上一话",
        "ReaderReleasePrevChapter" => "松手进入上一话",
        "ReaderWheelPrevChapter" => "继续向上滚动进入上一话",

        "FitModeWidth" => "宽度",
        "FitModeHeight" => "高度",
        "FitModeBest" => "最佳",
        "FitModeActual" => "原图",

        "SettingsReadingMode" => "阅读模式",
        "SettingsLayout" => "页面布局",
        "SettingsLayoutSingle" => "单页",
        "SettingsLayoutDouble" => "双页",

        "NovelPageMode" => "翻页动画",
        "NovelModeSlide" => "左右平移",
        "NovelModeCover" => "覆盖翻页",
        "NovelModeFade" => "淡入淡出",
        "NovelModeScroll" => "上下滚动",
        "NovelTheme" => "护眼主题",
        "NovelThemePaper" => "白纸",
        "NovelThemeSepia" => "羊皮纸",
        "NovelThemeGreen" => "护眼绿",
        "NovelThemeSlate" => "深灰",
        "NovelThemeOled" => "纯黑",
        "NovelColumns" => "排版栏数",
        "NovelColumnsSingle" => "单栏",
        "NovelColumnsDouble" => "双栏",
        "NovelFontSize" => "字号",
        "NovelLineHeight" => "行距",
        "NovelPadding" => "左右边距",
        "NovelVerticalPadding" => "上下边距",
        "NovelParagraphSpacing" => "段落间距",
        "NovelConvertSc" => "繁转简",
        "NovelEmptyChapter" => "当前章节暂无正文内容",
        "NovelTapToClose" => "点击任意处或按 Esc 关闭插图预览",
        "NovelLoading" => "正在加载章节...",
        _ => key,
    }
}

fn en_us(key: &'static str) -> &'static str {
    match key {
        "ReaderBack" => "Back",
        "ReaderScroll" => "Scroll",
        "ReaderPageFlip" => "Page Flip",
        "ReaderFitWidth" => "Fit Width",
        "ReaderZoomIn" => "Zoom In",
        "ReaderZoomOut" => "Zoom Out",
        "ReaderNoImages" => "No images found",
        "ReaderFit" => "Fit",
        "ReaderLayout" => "Double",
        "ReaderPrev" => "Prev",
        "ReaderNext" => "Next",
        "ReaderPrevChapter" => "Previous chapter",
        "ReaderNextChapter" => "Next chapter",
        "ReaderFullscreen" => "Fullscreen",
        "ReaderExitFullscreen" => "Exit Fullscreen",
        "ReaderBackToolTip" => "Back (Esc)",
        "ReaderModeToolTip" => "Toggle mode",
        "ReaderLayoutToolTip" => "Single / Double",
        "ReaderFitToolTip" => "Fit mode",
        "ReaderFullscreenToolTip" => "Fullscreen (F)",
        "ReaderSettings" => "Reader Settings",
        "ReaderChapters" => "Chapters",
        "ReaderEnd" => "The End",
        "ReaderRTL" => "RTL",
        "ReaderResetZoom" => "Reset Zoom",
        "ReaderJumpToPage" => "Jump to page",
        "ReaderJumpPageLabel" => "Page",
        "ReaderJumpConfirm" => "Go",
        "ReaderJumpPlaceholder" => "Page",
        "ReaderWindowMinimize" => "Minimize",
        "ReaderWindowMaximize" => "Maximize",
        "ReaderWindowRestore" => "Restore",
        "ReaderWindowClose" => "Close Window",
        "ReaderLoading" => "Loading...",
        "ReaderSaveImage" => "Save Image",
        "ReaderStatusBar" => "Status Bar",
        "ReaderPageGap" => "Page Gap",
        "ReaderPullNextChapter" => "Pull up for next chapter",
        "ReaderReleaseNextChapter" => "Release for next chapter",
        "ReaderWheelNextChapter" => "Keep scrolling down for next chapter",
        "ReaderPullPrevChapter" => "Pull down for previous chapter",
        "ReaderReleasePrevChapter" => "Release for previous chapter",
        "ReaderWheelPrevChapter" => "Keep scrolling up for previous chapter",

        "FitModeWidth" => "Width",
        "FitModeHeight" => "Height",
        "FitModeBest" => "Best",
        "FitModeActual" => "Actual",

        "SettingsReadingMode" => "Reading Mode",
        "SettingsLayout" => "Page Layout",
        "SettingsLayoutSingle" => "Single",
        "SettingsLayoutDouble" => "Double",

        "NovelPageMode" => "Page Flip",
        "NovelModeSlide" => "Slide",
        "NovelModeCover" => "Cover",
        "NovelModeFade" => "Fade",
        "NovelModeScroll" => "Scroll",
        "NovelTheme" => "Theme",
        "NovelThemePaper" => "Paper",
        "NovelThemeSepia" => "Sepia",
        "NovelThemeGreen" => "Green",
        "NovelThemeSlate" => "Slate",
        "NovelThemeOled" => "OLED",
        "NovelColumns" => "Columns",
        "NovelColumnsSingle" => "Single",
        "NovelColumnsDouble" => "Double",
        "NovelFontSize" => "Font Size",
        "NovelLineHeight" => "Line Height",
        "NovelPadding" => "Side Margin",
        "NovelVerticalPadding" => "Top/Bottom Margin",
        "NovelParagraphSpacing" => "Paragraph Gap",
        "NovelConvertSc" => "Trad → Simp",
        "NovelEmptyChapter" => "No text content in this chapter",
        "NovelTapToClose" => "Click anywhere or press Esc to close preview",
        "NovelLoading" => "Loading chapter...",
        _ => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_reader_and_novel_keys() {
        assert_eq!(t(BentoLocale::ZhCn, "ReaderBack"), "返回");
        assert_eq!(t(BentoLocale::EnUs, "ReaderBack"), "Back");
        assert_eq!(t(BentoLocale::ZhCn, "NovelThemeSepia"), "羊皮纸");
        assert_eq!(t(BentoLocale::EnUs, "NovelThemeSepia"), "Sepia");
        assert_eq!(pages_count(BentoLocale::ZhCn, 18), "18 页");
        assert_eq!(pages_count(BentoLocale::EnUs, 18), "18 p");
        assert_eq!(t(BentoLocale::ZhCn, "ReaderPullPrevChapter"), "继续下拉进入上一话");
        assert_eq!(t(BentoLocale::EnUs, "ReaderPullPrevChapter"), "Pull down for previous chapter");
        assert_eq!(t(BentoLocale::ZhCn, "ReaderReleasePrevChapter"), "松手进入上一话");
        assert_eq!(t(BentoLocale::EnUs, "ReaderWheelPrevChapter"), "Keep scrolling up for previous chapter");
    }
}
