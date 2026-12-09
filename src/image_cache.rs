//! Bounded LRU image cache, MIME detection, dimension parsing, and data-URI helpers.

use std::collections::{HashMap, VecDeque};
use std::path::Path;

use base64::Engine;
use nsh_core::element::ImageSrc;
use nsh_core::geometry::{px, size};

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
}

/// Bounded LRU cache evicting oldest entries when exceeding entry count or byte budget.
pub struct ImageLruCache {
    entries: HashMap<String, CachedImage>,
    order: VecDeque<String>,
    total_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl ImageLruCache {
    /// Creates an empty LRU cache with the specified entry and byte limits.
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    /// Looks up `key`, promoting it to most-recently-used if present.
    pub fn get(&mut self, key: &str) -> Option<CachedImage> {
        let val = self.entries.get(key)?.clone();
        self.touch(key);
        Some(val)
    }

    /// Inserts or replaces `key` and evicts oldest entries if over budget.
    pub fn insert(&mut self, key: String, value: CachedImage) {
        let new_len = value.data_url.len();
        if new_len > self.max_bytes {
            return;
        }
        if let Some(old) = self.entries.insert(key.clone(), value) {
            self.total_bytes = self.total_bytes.saturating_sub(old.data_url.len());
        }
        self.total_bytes += new_len;
        self.touch(&key);
        self.evict();
    }

    /// Removes all cached entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.total_bytes = 0;
    }

    /// Returns the number of currently cached entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache holds zero entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_owned());
    }

    fn evict(&mut self) {
        while self.entries.len() > self.max_entries || self.total_bytes > self.max_bytes {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.data_url.len());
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

/// Encodes raw image bytes into a `data:<mime>;base64,...` URI.
pub fn to_data_url(data: &[u8]) -> String {
    let mime = mime_from_bytes(data);
    let b64 = base64::engine::general_purpose::STANDARD.encode(data);
    format!("data:{mime};base64,{b64}")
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
}
