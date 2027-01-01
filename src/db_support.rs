//! Optional `redb` database opening, corruption detection, and safe quarantine helpers.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use redb::{Database, DatabaseError, StorageError};

/// Returns `true` when `err` indicates on-disk file corruption rather than a lock
/// conflict or a schema upgrade requirement.
///
/// `DatabaseError::UpgradeRequired` deliberately returns `false` so existing user
/// data is never silently quarantined or overwritten during upgrades.
pub fn is_corrupt_db_error(err: &DatabaseError) -> bool {
    match err {
        DatabaseError::Storage(StorageError::Corrupted(_)) => true,
        DatabaseError::Storage(StorageError::Io(io_err)) => {
            io_err.kind() == std::io::ErrorKind::InvalidData
        }
        _ => false,
    }
}

/// Opens (or creates) a `redb` database at `path`.
///
/// If opening fails with a corruption error on an existing file, quarantines the
/// corrupt file to `<filename>.corrupt-<ts>[-<seq>]` and recreates a clean DB.
/// Refuses to overwrite `UpgradeRequired` databases or already-open healthy databases.
pub fn open_or_quarantine_db(path: &Path, label: &str) -> Result<Database, String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "create {label} database directory {}: {e}",
                parent.display()
            )
        })?;
    }
    match Database::create(path) {
        Ok(d) => Ok(d),
        Err(first_err) if path.is_file() && is_corrupt_db_error(&first_err) => {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("data.redb");
            let mut backup = path.with_file_name(format!("{file_name}.corrupt-{ts}"));
            let mut seq = 1u32;
            while backup.exists() {
                backup = path.with_file_name(format!("{file_name}.corrupt-{ts}-{seq}"));
                seq += 1;
            }
            if let Err(rename_err) = std::fs::rename(path, &backup) {
                return Err(format!(
                    "quarantine corrupt {label} database {} to {}: {rename_err} (original error: {first_err})",
                    path.display(),
                    backup.display()
                ));
            }
            Database::create(path)
                .map_err(|e| format!("recreate {label} redb database {}: {e}", path.display()))
        }
        Err(first_err @ DatabaseError::UpgradeRequired(_)) => Err(format!(
            "{label} database {} requires a schema upgrade ({first_err}); refusing to overwrite existing data",
            path.display()
        )),
        Err(first_err) => Err(format!(
            "open {label} redb database {}: {first_err}",
            path.display()
        )),
    }
}

/// Opens (or creates) a rebuildable cache `redb` database at `path`.
/// If opening fails with a corruption error, deletes the corrupt file and recreates it.
pub fn open_or_recreate_cache_db(path: &Path, label: &str) -> Result<Database, String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create {label} directory {}: {e}", parent.display()))?;
    }
    match Database::create(path) {
        Ok(d) => Ok(d),
        Err(first_err) if path.is_file() && is_corrupt_db_error(&first_err) => {
            let _ = std::fs::remove_file(path);
            Database::create(path).map_err(|e| {
                format!(
                    "recreate {label} database {}: {e} (was: {first_err})",
                    path.display()
                )
            })
        }
        Err(first_err) => Err(format!(
            "open {label} database {}: {first_err}",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("mochi-db-{label}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn upgrade_required_is_not_classified_as_corrupt() {
        assert!(!is_corrupt_db_error(&DatabaseError::UpgradeRequired(1)));
        assert!(is_corrupt_db_error(&DatabaseError::Storage(
            StorageError::Corrupted("bad page".to_owned())
        )));
    }

    #[test]
    fn open_or_quarantine_recovers_corrupt_files_and_skips_locked_db() {
        let dir = unique_temp_dir("quarantine");
        let db_path = dir.join("reader.redb");
        std::fs::write(&db_path, vec![0xDEu8; 4096]).unwrap();

        let live = open_or_quarantine_db(&db_path, "test").expect("corrupt db recreated");
        let err = open_or_quarantine_db(&db_path, "test").expect_err("locked db must fail");
        assert!(err.contains("open test redb database"));
        drop(live);

        let backups: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("reader.redb.corrupt-")
            })
            .collect();
        assert_eq!(backups.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
