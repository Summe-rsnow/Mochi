//! Cross-platform storage path resolution shared by reader apps (`Mango`, `Matcha`).
//!
//! Ensures desktop targets (`LOCALAPPDATA` / `dirs::data_local_dir`) and Android
//! (`HOME` / `/data/data/<pkg>/files`) share one source of truth.

use std::path::PathBuf;

/// Root application data directory for `app_name` (desktop) / `android_pkg` (Android).
pub fn app_data_dir(app_name: &str, android_pkg: &str) -> PathBuf {
    #[cfg(not(target_os = "android"))]
    {
        let _ = android_pkg;
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(std::env::temp_dir);
        base.join(app_name)
    }
    #[cfg(target_os = "android")]
    {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(format!("/data/data/{android_pkg}/files")))
            .join(app_name)
    }
}

/// Default `redb` database file inside [`app_data_dir`].
pub fn app_db_path(app_name: &str, android_pkg: &str, db_file: &str) -> PathBuf {
    app_data_dir(app_name, android_pkg).join(db_file)
}

/// Root cache directory for `app_name`, preferring Android app-private cache storage when available.
pub fn app_cache_dir(app_name: &str, android_pkg: &str, android_cache_sub: &str) -> PathBuf {
    #[cfg(not(target_os = "android"))]
    {
        let _ = android_cache_sub;
        app_data_dir(app_name, android_pkg).join("cache")
    }
    #[cfg(target_os = "android")]
    {
        let app_cache = PathBuf::from(format!("/data/data/{android_pkg}/cache"));
        if app_cache.is_dir() || std::fs::create_dir_all(&app_cache).is_ok() {
            app_cache.join(android_cache_sub)
        } else {
            app_data_dir(app_name, android_pkg).join("cache")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_expected_leaf_names() {
        let data = app_data_dir("TestReader", "com.example.reader");
        assert_eq!(
            data.file_name().and_then(|s| s.to_str()),
            Some("TestReader")
        );
        let db = app_db_path("TestReader", "com.example.reader", "reader.redb");
        assert_eq!(db.parent(), Some(data.as_path()));
        assert_eq!(db.file_name().and_then(|s| s.to_str()), Some("reader.redb"));
    }
}
