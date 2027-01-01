//! Bounded LRU image cache, MIME detection, dimension parsing, and data-URI helpers.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use bento::sanitize_filename_segment;
use nsh_core::element::ImageSrc;
use nsh_core::file_dialog::FileFilter;
use nsh_core::geometry::{px, size};
use nsh_core::prelude::{blocking, file_dialog};

/// Maximum allowed single image payload (50 MiB).
pub const MAX_IMAGE_SIZE: u64 = 50 * 1024 * 1024;

/// Fallback natural pixel size when header dimensions cannot be decoded.
pub const FALLBACK_PAGE_SIZE: (f32, f32) = (800.0, 1200.0);

/// A cached encoded image data URL along with its natural pixel dimensions.
#[derive(Clone, Debug, PartialEq)]
pub struct CachedImage {
    pub data_url: String,
    pub width: f32,
    pub height: f32,
}

impl CachedImage {
    /// Converts this cached image into a sized NSH [`ImageSrc`].
    pub fn to_image_src(&self) -> ImageSrc {
        ImageSrc::from(self.data_url.clone()).size(size(px(self.width), px(self.height)))
    }

    /// Estimates the uncompressed RGBA8 bitmap footprint (`width * height * 4` bytes).
    pub fn estimated_decoded_bytes(&self) -> usize {
        let w = (self.width.max(1.0).ceil()) as usize;
        let h = (self.height.max(1.0).ceil()) as usize;
        w.saturating_mul(h).saturating_mul(4)
    }
}

/// Snapshot of [`ImageLruCache`] entry count, encoded data-URL bytes, and estimated RGBA bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ImageCacheStats {
    pub entries: usize,
    pub encoded_bytes: usize,
    pub estimated_decoded_bytes: usize,
}

/// Thread-safe generation token allowing background image decode/fetch workers to
/// cancel stale chapter tasks immediately when switching chapters or exiting.
#[derive(Clone, Debug, Default)]
pub struct ChapterRequestGate {
    epoch: Arc<AtomicU64>,
}

impl ChapterRequestGate {
    /// Creates a new gate initialized at generation `0`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the generation counter and returns the new active token.
    pub fn advance(&self) -> u64 {
        self.epoch.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }

    /// Returns the currently active generation token.
    pub fn current(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    /// Returns `true` if `token` still matches the active chapter generation.
    pub fn is_current(&self, token: u64) -> bool {
        self.current() == token
    }
}

struct CacheEntry {
    key: Arc<str>,
    image: CachedImage,
    decoded_bytes: usize,
    stamp: u64,
}

/// Bounded LRU cache evicting oldest entries when exceeding entry count, encoded bytes,
/// or optional estimated decoded RGBA byte budget.
pub struct ImageLruCache {
    entries: HashMap<Arc<str>, CacheEntry>,
    order: VecDeque<(Arc<str>, u64)>,
    next_stamp: u64,
    total_bytes: usize,
    total_decoded_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    max_decoded_bytes: Option<usize>,
}

impl ImageLruCache {
    /// Creates an empty LRU cache with the specified entry and encoded-byte limits.
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            next_stamp: 0,
            total_bytes: 0,
            total_decoded_bytes: 0,
            max_entries,
            max_bytes,
            max_decoded_bytes: None,
        }
    }

    /// Creates an empty LRU cache enforcing both encoded-byte and estimated decoded-RGBA budgets.
    pub fn with_decoded_budget(
        max_entries: usize,
        max_bytes: usize,
        max_decoded_bytes: usize,
    ) -> Self {
        let mut cache = Self::new(max_entries, max_bytes);
        cache.max_decoded_bytes = Some(max_decoded_bytes);
        cache
    }

    /// Returns current entry count, encoded bytes, and estimated decoded RGBA bytes.
    pub fn stats(&self) -> ImageCacheStats {
        ImageCacheStats {
            entries: self.entries.len(),
            encoded_bytes: self.total_bytes,
            estimated_decoded_bytes: self.total_decoded_bytes,
        }
    }

    /// Looks up `key`, promoting it to most-recently-used if present in O(1) amortized time
    /// without allocating a new key string.
    pub fn get(&mut self, key: &str) -> Option<CachedImage> {
        let stamp = self.bump_stamp();
        let entry = self.entries.get_mut(key)?;
        entry.stamp = stamp;
        let val = entry.image.clone();
        self.order.push_back((Arc::clone(&entry.key), stamp));
        self.maybe_compact();
        Some(val)
    }

    /// Inserts or replaces `key` and evicts oldest entries if over budget.
    pub fn insert(&mut self, key: String, value: CachedImage) {
        let new_len = value.data_url.len();
        let new_decoded = value.estimated_decoded_bytes();
        if self.max_entries == 0
            || new_len > self.max_bytes
            || self
                .max_decoded_bytes
                .is_some_and(|limit| new_decoded > limit)
        {
            if let Some(old) = self.entries.remove(key.as_str()) {
                self.total_bytes = self.total_bytes.saturating_sub(old.image.data_url.len());
                self.total_decoded_bytes =
                    self.total_decoded_bytes.saturating_sub(old.decoded_bytes);
            }
            return;
        }
        let stamp = self.bump_stamp();
        let arc_key: Arc<str> = Arc::from(key);
        if let Some(old) = self.entries.insert(
            Arc::clone(&arc_key),
            CacheEntry {
                key: Arc::clone(&arc_key),
                image: value,
                decoded_bytes: new_decoded,
                stamp,
            },
        ) {
            self.total_bytes = self.total_bytes.saturating_sub(old.image.data_url.len());
            self.total_decoded_bytes = self.total_decoded_bytes.saturating_sub(old.decoded_bytes);
        }
        self.total_bytes = self.total_bytes.saturating_add(new_len);
        self.total_decoded_bytes = self.total_decoded_bytes.saturating_add(new_decoded);
        self.order.push_back((arc_key, stamp));
        self.evict();
        self.maybe_compact();
    }

    /// Trims oldest entries down to the given temporary budget (e.g. on backgrounding).
    pub fn trim_to_budget(
        &mut self,
        target_entries: usize,
        target_encoded_bytes: usize,
        target_decoded_bytes: Option<usize>,
    ) {
        while self.entries.len() > target_entries
            || self.total_bytes > target_encoded_bytes
            || target_decoded_bytes.is_some_and(|limit| self.total_decoded_bytes > limit)
        {
            if !self.evict_one() {
                break;
            }
        }
        self.maybe_compact();
    }

    /// Retains at most `keep_numerator / keep_denominator` of current entries/bytes
    /// (useful on memory pressure or backgrounding without clearing active visible items).
    pub fn trim_fraction(&mut self, keep_numerator: usize, keep_denominator: usize) {
        if keep_denominator == 0 || keep_numerator == 0 {
            self.clear();
            return;
        }
        let target_entries = self.entries.len().saturating_mul(keep_numerator) / keep_denominator;
        let target_encoded = self.total_bytes.saturating_mul(keep_numerator) / keep_denominator;
        let target_decoded = self
            .max_decoded_bytes
            .map(|_| self.total_decoded_bytes.saturating_mul(keep_numerator) / keep_denominator);
        self.trim_to_budget(target_entries, target_encoded, target_decoded);
    }

    /// Removes all cached entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.next_stamp = 0;
        self.total_bytes = 0;
        self.total_decoded_bytes = 0;
    }

    /// Returns the number of currently cached entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache holds zero entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn bump_stamp(&mut self) -> u64 {
        self.next_stamp = self.next_stamp.wrapping_add(1);
        self.next_stamp
    }

    fn maybe_compact(&mut self) {
        let threshold = self.entries.len().saturating_mul(4).max(64);
        if self.order.len() > threshold {
            let mut active: Vec<(u64, Arc<str>)> = self
                .entries
                .iter()
                .map(|(k, e)| (e.stamp, Arc::clone(k)))
                .collect();
            active.sort_unstable_by_key(|(stamp, _)| *stamp);
            self.order = active.into_iter().map(|(s, k)| (k, s)).collect();
        }
    }

    fn evict_one(&mut self) -> bool {
        while let Some((oldest, stamp)) = self.order.pop_front() {
            let is_live = self.entries.get(&oldest).is_some_and(|e| e.stamp == stamp);
            if !is_live {
                continue;
            }
            if let Some(removed) = self.entries.remove(&oldest) {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(removed.image.data_url.len());
                self.total_decoded_bytes = self
                    .total_decoded_bytes
                    .saturating_sub(removed.decoded_bytes);
            }
            return true;
        }
        false
    }

    fn evict(&mut self) {
        while self.entries.len() > self.max_entries
            || self.total_bytes > self.max_bytes
            || self
                .max_decoded_bytes
                .is_some_and(|limit| self.total_decoded_bytes > limit)
        {
            if !self.evict_one() {
                break;
            }
        }
    }
}

/// Infers an image MIME type from magic bytes.
pub fn mime_from_bytes(data: &[u8]) -> &'static str {
    if data.starts_with(b"\x89PNG") {
        return "image/png";
    }
    if data.starts_with(b"GIF8") {
        return "image/gif";
    }
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return "image/webp";
    }
    if data.starts_with(b"BM") {
        return "image/bmp";
    }
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "image/jpeg";
    }
    "image/jpeg"
}

/// Infers a lowercase file extension (`"png"`, `"webp"`, `"gif"`, `"bmp"`, `"jpg"`) from magic bytes.
pub fn ext_from_bytes(data: &[u8]) -> &'static str {
    match mime_from_bytes(data) {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        _ => "jpg",
    }
}

/// Encodes raw image bytes into a `data:<mime>;base64,...` URI in a single allocation.
pub fn to_data_url(data: &[u8]) -> String {
    let mime = mime_from_bytes(data);
    let prefix_len = "data:".len() + mime.len() + ";base64,".len();
    let encoded_len = base64::encoded_len(data.len(), true).unwrap_or(0);
    let mut out = String::with_capacity(prefix_len + encoded_len);
    out.push_str("data:");
    out.push_str(mime);
    out.push_str(";base64,");
    base64::engine::general_purpose::STANDARD.encode_string(data, &mut out);
    out
}

/// Clamps parsed image dimensions to safe finite layout bounds.
pub fn sanitize_dims(dim: imagesize::ImageSize) -> (f32, f32) {
    let w = (dim.width as f32).clamp(1.0, 32768.0);
    let h = (dim.height as f32).clamp(1.0, 32768.0);
    if w.is_finite() && h.is_finite() {
        (w, h)
    } else {
        FALLBACK_PAGE_SIZE
    }
}

/// Parses natural image dimensions from an on-disk file, falling back to [`FALLBACK_PAGE_SIZE`].
pub fn dimensions_from_file(path: &Path) -> (f32, f32) {
    imagesize::size(path)
        .map(sanitize_dims)
        .unwrap_or(FALLBACK_PAGE_SIZE)
}

/// Parses natural image dimensions from raw bytes, falling back to [`FALLBACK_PAGE_SIZE`].
pub fn dimensions_from_bytes(data: &[u8]) -> (f32, f32) {
    imagesize::blob_size(data)
        .map(sanitize_dims)
        .unwrap_or(FALLBACK_PAGE_SIZE)
}

/// Encodes raw image bytes into a [`CachedImage`] with parsed natural dimensions.
pub fn cached_image_from_bytes(data: &[u8]) -> CachedImage {
    let (width, height) = dimensions_from_bytes(data);
    CachedImage {
        data_url: to_data_url(data),
        width,
        height,
    }
}

/// Outcome of a desktop save-page dialog operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavePageOutcome {
    Saved(PathBuf),
    Cancelled,
}

/// Errors returned while saving a reader page image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavePageError {
    DialogFailed(String),
    WriteFailed(String),
}

/// Builds a sanitized `<series>_<chapter>_p<001>.<ext>` filename for saving a comic page.
pub fn suggested_page_filename(
    series_name: &str,
    chapter_name: &str,
    page_idx: usize,
    bytes: &[u8],
) -> String {
    let ext = ext_from_bytes(bytes);
    let safe_series = sanitize_filename_segment(series_name);
    let safe_ch = sanitize_filename_segment(chapter_name);
    format!("{safe_series}_{safe_ch}_p{:03}.{ext}", page_idx + 1)
}

/// Prompts the user with a native Save dialog and writes `bytes` to the chosen path.
pub async fn save_page_bytes_dialog(
    series_name: &str,
    chapter_name: &str,
    page_idx: usize,
    bytes: &[u8],
) -> Result<SavePageOutcome, SavePageError> {
    let ext = ext_from_bytes(bytes);
    let filename = suggested_page_filename(series_name, chapter_name, page_idx, bytes);
    let mut exts = vec![ext];
    for fallback in ["jpg", "png", "webp"] {
        if fallback != ext {
            exts.push(fallback);
        }
    }
    let dialog = file_dialog()
        .file_name(&filename)
        .filter(FileFilter::new("Image", exts));
    match dialog.save_file().await {
        Ok(Some(dest)) => {
            let data = bytes.to_vec();
            let dest_write = dest.clone();
            blocking(move || std::fs::write(&dest_write, &data))
                .await
                .map_err(|e| SavePageError::WriteFailed(e.to_string()))?
                .map(|()| SavePageOutcome::Saved(dest))
                .map_err(|e| SavePageError::WriteFailed(e.to_string()))
        }
        Ok(None) => Ok(SavePageOutcome::Cancelled),
        Err(e) => Err(SavePageError::DialogFailed(e)),
    }
}

/// Writes `bytes` as `filename` into the first writable directory in `dirs` (for mobile saves).
pub fn save_page_bytes_to_dirs(
    filename: &str,
    bytes: &[u8],
    dirs: &[PathBuf],
) -> Result<PathBuf, String> {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let safe_name = sanitize_filename_segment(base);
    let mut last_err = String::from("no writable output directory");
    for dir in dirs {
        match std::fs::create_dir_all(dir) {
            Ok(()) => {
                let dest = dir.join(&safe_name);
                match std::fs::write(&dest, bytes) {
                    Ok(()) => return Ok(dest),
                    Err(e) => last_err = e.to_string(),
                }
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(last_err)
}

/// Bounded thread-safe L1 image cache wrapping [`ImageLruCache`] with a [`std::sync::Mutex`]
/// so `Matcha` and `Mango` do not need to duplicate cache boilerplate or pull in `parking_lot`.
pub struct BoundedImageCache {
    inner: Mutex<ImageLruCache>,
    max_entries: usize,
    max_bytes: usize,
    max_decoded_bytes: usize,
}

impl BoundedImageCache {
    /// Standard Mochi L1 reader cache budget (`96` entries, `64 MiB` encoded, `256 MiB` decoded RGBA).
    pub fn standard() -> Self {
        Self::new(96, 64 * 1024 * 1024, 256 * 1024 * 1024)
    }

    pub fn new(max_entries: usize, max_bytes: usize, max_decoded_bytes: usize) -> Self {
        Self {
            inner: Mutex::new(ImageLruCache::with_decoded_budget(
                max_entries,
                max_bytes,
                max_decoded_bytes,
            )),
            max_entries,
            max_bytes,
            max_decoded_bytes,
        }
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, ImageLruCache> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get(&self, key: &str) -> Option<CachedImage> {
        self.lock_inner().get(key)
    }

    pub fn insert(&self, key: String, value: CachedImage) {
        self.lock_inner().insert(key, value);
    }

    pub fn clear(&self) {
        *self.lock_inner() = ImageLruCache::with_decoded_budget(
            self.max_entries,
            self.max_bytes,
            self.max_decoded_bytes,
        );
    }

    pub fn trim_on_background(&self) {
        self.lock_inner().trim_fraction(1, 3);
    }

    pub fn stats(&self) -> ImageCacheStats {
        self.lock_inner().stats()
    }

    pub fn len(&self) -> usize {
        self.lock_inner().len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock_inner().is_empty()
    }
}

fn validated_local_file(path: &Path) -> Result<PathBuf, String> {
    let canonical = path
        .canonicalize()
        .map_err(|_| format!("Invalid image path: {}", path.display()))?;
    let meta = std::fs::metadata(&canonical)
        .map_err(|_| format!("Image not found: {}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("Image path is not a file: {}", path.display()));
    }
    if meta.len() > MAX_IMAGE_SIZE {
        return Err(format!(
            "Image too large ({} MB, max {} MB)",
            meta.len() / (1024 * 1024),
            MAX_IMAGE_SIZE / (1024 * 1024)
        ));
    }
    Ok(canonical)
}

/// Validates an on-disk image file against [`MAX_IMAGE_SIZE`] and returns an [`ImageSrc`]
/// populated with parsed natural pixel dimensions (`FALLBACK_PAGE_SIZE` on unrecognized headers).
pub fn load_local_file_image_src(path: &Path) -> Result<ImageSrc, String> {
    let canonical = validated_local_file(path)?;
    let (width, height) = dimensions_from_file(&canonical);
    Ok(ImageSrc::from(clean_canonical_path(&canonical)).size(size(px(width), px(height))))
}

/// Validates an on-disk image file against [`MAX_IMAGE_SIZE`] and reads its raw bytes
/// from the same open file handle via a bounded reader to avoid size-check TOCTOU races.
pub fn read_local_file_bytes(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let canonical = path
        .canonicalize()
        .map_err(|_| format!("Invalid image path: {}", path.display()))?;
    let file = std::fs::File::open(&canonical)
        .map_err(|_| format!("Image not found: {}", path.display()))?;
    let meta = file
        .metadata()
        .map_err(|_| format!("Image not found: {}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("Image path is not a file: {}", path.display()));
    }
    if meta.len() > MAX_IMAGE_SIZE {
        return Err(format!(
            "Image too large ({} MB, max {} MB)",
            meta.len() / (1024 * 1024),
            MAX_IMAGE_SIZE / (1024 * 1024)
        ));
    }
    let mut bytes = Vec::with_capacity(meta.len().min(MAX_IMAGE_SIZE) as usize);
    file.take(MAX_IMAGE_SIZE.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed to read image: {e}"))?;
    if bytes.len() as u64 > MAX_IMAGE_SIZE {
        return Err(format!(
            "Image too large (max {} MB)",
            MAX_IMAGE_SIZE / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

/// Strips Windows extended-length `\\?\` drive prefixes for NSH file image paths.
pub fn clean_canonical_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    #[cfg(windows)]
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        let bytes = stripped.as_bytes();
        if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return stripped.to_owned();
        }
    }
    raw.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_magic_bytes_including_png() {
        assert_eq!(mime_from_bytes(b"\x89PNG\r\n\x1a\nxxxx"), "image/png");
        assert_eq!(mime_from_bytes(b"\xFF\xD8\xFF\xE0"), "image/jpeg");
        assert_eq!(mime_from_bytes(b"GIF89a"), "image/gif");
        assert_eq!(mime_from_bytes(b"RIFF\x00\x00\x00\x00WEBP"), "image/webp");
        assert_eq!(mime_from_bytes(b"BM\x00\x00"), "image/bmp");
        assert_eq!(ext_from_bytes(b"\x89PNG\r\n\x1a\nxxxx"), "png");
        assert_eq!(ext_from_bytes(b"\xFF\xD8\xFF\xE0"), "jpg");
        assert_eq!(ext_from_bytes(b"GIF89a"), "gif");
        assert_eq!(ext_from_bytes(b"RIFF\x00\x00\x00\x00WEBP"), "webp");
        assert_eq!(ext_from_bytes(b"BM\x00\x00"), "bmp");
    }

    #[test]
    fn lru_cache_evicts_oldest_when_over_capacity() {
        let mut cache = ImageLruCache::new(16, 1024 * 1024);
        for i in 0..24 {
            cache.insert(
                format!("k{i}"),
                CachedImage {
                    data_url: format!("v{i}"),
                    width: 100.0,
                    height: 150.0,
                },
            );
        }
        assert_eq!(cache.len(), 16);
        assert!(cache.get("k0").is_none());
        assert!(cache.get("k23").is_some());
    }

    #[test]
    fn lru_cache_touch_byte_budget_replace_and_compaction() {
        let item = |payload: &str| CachedImage {
            data_url: payload.to_owned(),
            width: 10.0,
            height: 20.0,
        };

        // Zero entry capacity refuses inserts.
        let mut zero = ImageLruCache::new(0, 1024);
        zero.insert("a".into(), item("1234"));
        assert!(zero.is_empty());

        // Single entry larger than byte budget is skipped without evicting existing items.
        let mut cache = ImageLruCache::new(3, 12);
        cache.insert("a".into(), item("aaaa")); // 4 bytes
        cache.insert("b".into(), item("bbbb")); // 4 bytes (total 8)
        cache.insert("huge".into(), item("1234567890123")); // 13 bytes > max_bytes
        assert_eq!(cache.len(), 2);
        assert!(cache.get("a").is_some()); // "a" touched -> "b" is now LRU

        // Inserting "c" (4 bytes) exceeds 12-byte budget only when "d" pushes over 12.
        cache.insert("c".into(), item("cccc")); // 12 bytes total: b, a, c
        assert_eq!(cache.len(), 3);
        cache.insert("d".into(), item("dddd")); // must evict "b" (oldest), keeping "a" & "c"
        assert_eq!(cache.len(), 3);
        assert!(cache.get("b").is_none());
        assert!(cache.get("a").is_some());
        assert!(cache.get("c").is_some());
        assert!(cache.get("d").is_some());

        // Replacing an existing key updates byte budget accurately and promotes to MRU.
        cache.insert("a".into(), item("aaaaaaaa")); // 8 bytes -> total 8+4+4=16 -> evicts "c" then "d"? Wait: c=4, d=4 -> evicting c leaves 12 (d=4, a=8)
        assert_eq!(cache.len(), 2);
        assert!(cache.get("c").is_none());
        assert!(cache.get("d").is_some());
        assert!(cache.get("a").is_some());

        // Repeated touches trigger queue compaction cleanly while preserving LRU order.
        for _ in 0..80 {
            assert!(cache.get("d").is_some());
        }
        cache.insert("e".into(), item("eeee")); // 4 bytes + d(4) + a(8) -> evicts "a" (LRU), keeps "d"
        assert!(cache.get("a").is_none());
        assert!(cache.get("d").is_some());
        assert!(cache.get("e").is_some());

        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn suggested_page_filename_sanitizes_and_detects_extension() {
        let png = b"\x89PNG\r\n\x1a\nxxxx";
        let name = suggested_page_filename("My:Series?", "Ch.1 / Intro", 4, png);
        assert_eq!(name, "My_Series__Ch.1 _ Intro_p005.png");
    }

    #[test]
    fn replacing_existing_key_with_oversized_payload_removes_stale_entry() {
        let item = |payload: &str| CachedImage {
            data_url: payload.to_owned(),
            width: 10.0,
            height: 20.0,
        };
        let mut cache = ImageLruCache::new(4, 10);
        cache.insert("k".into(), item("abcd"));
        assert_eq!(cache.stats().encoded_bytes, 4);
        assert!(cache.get("k").is_some());

        cache.insert("k".into(), item("12345678901"));
        assert!(cache.get("k").is_none());
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.stats().encoded_bytes, 0);
        assert_eq!(cache.stats().estimated_decoded_bytes, 0);
    }

    #[test]
    fn save_page_bytes_to_dirs_sanitizes_path_traversal() {
        let dir = std::env::temp_dir().join(format!(
            "mochi-save-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let saved =
            save_page_bytes_to_dirs("../../evil/page.png", b"png", std::slice::from_ref(&dir))
                .expect("save should succeed inside target dir");
        assert_eq!(saved.parent(), Some(dir.as_path()));
        let fname = saved.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert_eq!(fname, "page.png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lru_cache_decoded_budget_trim_and_chapter_gate() {
        // 100x100 RGBA8 = 40,000 decoded bytes per image; cap decoded budget at 90,000 (at most 2 images).
        let mut cache = ImageLruCache::with_decoded_budget(16, 1024 * 1024, 90_000);
        let mk = |tag: &str| CachedImage {
            data_url: tag.to_owned(),
            width: 100.0,
            height: 100.0,
        };
        cache.insert("p1".into(), mk("a"));
        cache.insert("p2".into(), mk("b"));
        cache.insert("p3".into(), mk("c"));
        let st = cache.stats();
        assert_eq!(st.entries, 2);
        assert_eq!(st.estimated_decoded_bytes, 80_000);
        assert!(cache.get("p1").is_none());
        assert!(cache.get("p2").is_some());
        assert!(cache.get("p3").is_some());

        // Background trim_fraction(1, 2) keeps at most 1 entry (p3, since p2 was touched before p3? Wait: get(p3) made p3 MRU).
        cache.trim_fraction(1, 2);
        assert_eq!(cache.len(), 1);
        assert!(cache.get("p3").is_some());

        let gate = ChapterRequestGate::new();
        let t0 = gate.current();
        let t1 = gate.advance();
        assert!(!gate.is_current(t0));
        assert!(gate.is_current(t1));

        let bounded = BoundedImageCache::standard();
        bounded.insert("b1".into(), mk("payload"));
        assert_eq!(bounded.len(), 1);
        assert!(bounded.get("b1").is_some());
        bounded.trim_on_background();
        bounded.clear();
        assert!(bounded.is_empty());
    }
}
