//! Built-in bilingual (`zh-CN` / `en-US`) reader UI copy loaded from
//! `assets/locales/*.json` via [`bento::LocaleCatalog`] and driven by `bento::i18n::bento_locale()`.

use bento::{BentoLocale, LocaleCatalog};
use nsh_core::prelude::SharedString;

static MOCHI_LOCALES: LocaleCatalog = LocaleCatalog::new(
    include_str!("../assets/locales/zh-CN.json"),
    include_str!("../assets/locales/en-US.json"),
);

/// Reactively translates a reader UI copy key using the active [`BentoLocale`].
pub fn tr(key: &'static str) -> SharedString {
    MOCHI_LOCALES.tr(key)
}

/// Translates a reader UI copy key for an explicit [`BentoLocale`].
pub fn t(locale: BentoLocale, key: &'static str) -> &'static str {
    MOCHI_LOCALES.t(locale, key)
}

/// Formats a comic chapter page count badge (e.g. `"24 页"` / `"24 p"`).
pub fn pages_count(locale: BentoLocale, count: u32) -> String {
    let count_s = count.to_string();
    MOCHI_LOCALES.tf(locale, "PagesCount", &[("count", &count_s)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_reader_and_novel_keys() {
        MOCHI_LOCALES.assert_valid("Mochi");
        assert_eq!(t(BentoLocale::ZhCn, "ReaderBack"), "返回");
        assert_eq!(t(BentoLocale::EnUs, "ReaderBack"), "Back");
        assert_eq!(t(BentoLocale::ZhCn, "NovelThemeSepia"), "羊皮纸");
        assert_eq!(t(BentoLocale::EnUs, "NovelThemeSepia"), "Sepia");
        assert_eq!(pages_count(BentoLocale::ZhCn, 18), "18 页");
        assert_eq!(pages_count(BentoLocale::EnUs, 18), "18 p");
        assert_eq!(
            t(BentoLocale::ZhCn, "ReaderPullPrevChapter"),
            "继续下拉进入上一话"
        );
        assert_eq!(
            t(BentoLocale::EnUs, "ReaderPullPrevChapter"),
            "Pull down for previous chapter"
        );
        assert_eq!(
            t(BentoLocale::ZhCn, "ReaderReleasePrevChapter"),
            "松手进入上一话"
        );
        assert_eq!(
            t(BentoLocale::EnUs, "ReaderWheelPrevChapter"),
            "Keep scrolling up for previous chapter"
        );
    }
}
