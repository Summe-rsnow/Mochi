//! Traditional-to-Simplified Chinese converter backed by `opencc-fmmseg`.

use std::sync::LazyLock;

use opencc_fmmseg::OpenCC;

static OPENCC: LazyLock<OpenCC> = LazyLock::new(OpenCC::new);

/// Converts Traditional Chinese text to Simplified Chinese when `enabled` is true.
pub fn to_simplified(input: &str, enabled: bool) -> String {
    if !enabled || input.is_empty() {
        return input.to_owned();
    }
    OPENCC.t2s(input, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_traditional_phrases_and_preserves_when_disabled() {
        assert_eq!(to_simplified("異世界轉生輕小說", true), "异世界转生轻小说");
        assert_eq!(to_simplified("異世界轉生輕小說", false), "異世界轉生輕小說");
        assert_eq!(to_simplified("頭髮與發現", true), "头发与发现");
        assert_eq!(to_simplified("", true), "");
    }
}
