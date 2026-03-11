//! Migration file discovery, parsing, and checksum utilities.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::{MigrateError, Result};

/// Safety classification for a migration.
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum Safety {
    /// Safe migration - can be applied automatically
    Safe,
    /// Unsafe migration - requires manual data migration script
    Unsafe,
}

/// Represents a parsed migration file.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MigrationFile {
    /// Parsed version number (the NNNN prefix)
    pub version: u32,
    /// Description parsed from filename (everything after NNNN-)
    pub description: String,
    /// Absolute path to the file
    pub path: PathBuf,
    /// Raw file contents
    pub content: String,
    /// SHA-256 hex digest of content
    pub checksum: String,
    /// Parsed safety classification from header comment
    pub safety: Safety,
    /// Data migration script path, if declared in header
    pub data_migration: Option<String>,
    /// Reason for unsafe migrations, if declared in header
    pub reason: Option<String>,
}

/// Discover and parse all migration files from a directory.
/// Returns files sorted by version number.
/// Errors on sequence gaps or unparseable filenames.
#[allow(dead_code)]
pub fn discover_migrations(dir: &Path) -> Result<Vec<MigrationFile>> {
    if !dir.exists() {
        return Err(MigrateError::DirNotFound {
            path: dir.display().to_string(),
        });
    }

    let mut migrations = Vec::new();

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        // Only process .tql files
        if path.extension().and_then(|s| s.to_str()) != Some("tql") {
            continue;
        }

        // Skip undo files (filenames containing "-undo-")
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.contains("-undo-") {
                continue;
            }
        }

        // Parse filename: NNNN-description.tql
        if let Some(_filename) = path.file_name().and_then(|s| s.to_str()) {
            let migration = parse_migration_file(&path)?;
            migrations.push(migration);
        }
    }

    // Sort by version number
    migrations.sort_by_key(|m| m.version);

    // Check for sequence gaps
    let mut expected = 1u32;
    for migration in &migrations {
        if migration.version != expected {
            return Err(MigrateError::SequenceGap {
                expected,
                found: migration.version,
            });
        }
        expected += 1;
    }

    Ok(migrations)
}

/// Parse a single migration file: reads content, computes checksum,
/// and extracts header fields.
#[allow(dead_code)]
pub fn parse_migration_file(path: &Path) -> Result<MigrationFile> {
    if !path.exists() {
        return Err(MigrateError::FileNotFound {
            path: path.display().to_string(),
        });
    }

    let content = std::fs::read_to_string(path)?;
    let checksum = checksum(&content);

    // Parse filename: NNNN-description.tql
    let filename =
        path.file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| MigrateError::FileNotFound {
                path: path.display().to_string(),
            })?;

    // Extract version and description from filename
    let (version, description) = parse_filename(filename)?;

    // Parse header comment block
    let (safety, data_migration, reason) = parse_header(&content);

    Ok(MigrationFile {
        version,
        description,
        path: path.to_path_buf(),
        content,
        checksum,
        safety,
        data_migration,
        reason,
    })
}

/// Parse filename to extract version and description.
/// Expected format: NNNN-description.tql
fn parse_filename(filename: &str) -> Result<(u32, String)> {
    let without_ext = filename
        .strip_suffix(".tql")
        .ok_or_else(|| MigrateError::FileNotFound {
            path: filename.to_string(),
        })?;

    let dot_idx = without_ext.find('-');

    match dot_idx {
        Some(idx) => {
            let version_str = &without_ext[..idx];
            let description = &without_ext[idx + 1..];

            let version: u32 = version_str
                .parse()
                .map_err(|_| MigrateError::FileNotFound {
                    path: filename.to_string(),
                })?;

            Ok((version, description.to_string()))
        }
        None => Err(MigrateError::FileNotFound {
            path: filename.to_string(),
        }),
    }
}

/// Parse header comment block to extract Safety, Reason and Data-migration fields.
/// Expected format:
/// # Migration NNNN: [description]
/// # Safety: SAFE|UNSAFE
/// # Reason: [reason]
/// # Data-migration: [path] (optional)
/// # Rollback: [path] (optional)
#[allow(dead_code)]
fn parse_header(content: &str) -> (Safety, Option<String>, Option<String>) {
    let mut safety = Safety::Safe;
    let mut data_migration = None;
    let mut reason = None;
    let mut found_safety = false;

    for line in content.lines() {
        let trimmed = line.trim();

        // Check for Safety field
        if trimmed.starts_with("# Safety:") {
            found_safety = true;
            let value = trimmed
                .strip_prefix("# Safety:")
                .unwrap_or("")
                .trim()
                .to_uppercase();

            if value == "UNSAFE" {
                safety = Safety::Unsafe;
            } else {
                safety = Safety::Safe;
            }
        }

        // Check for Reason field
        if trimmed.starts_with("# Reason:") {
            let value = trimmed
                .strip_prefix("# Reason:")
                .unwrap_or("")
                .trim()
                .to_string();

            if !value.is_empty() {
                reason = Some(value);
            }
        }

        // Check for Data-migration field
        if trimmed.starts_with("# Data-migration:") {
            let value = trimmed
                .trim_start_matches("# Data-migration:")
                .trim()
                .to_string();

            if !value.is_empty() {
                data_migration = Some(value);
            }
        }
    }

    if !found_safety {
        tracing::warn!("Migration file missing Safety header, defaulting to Safe");
    }

    (safety, data_migration, reason)
}

/// Compute SHA-256 hex digest of a string.
#[allow(dead_code)]
pub fn checksum(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_checksum() {
        let content = "test content";
        let result = checksum(content);
        assert_eq!(result.len(), 64);
    }

    #[test]
    fn test_checksum_known_input() {
        let empty_result = checksum("");
        assert_eq!(
            empty_result,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        let hello_result = checksum("hello");
        assert_eq!(
            hello_result,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn test_parse_filename() {
        let (version, desc) = parse_filename("0001-initial-schema.tql").unwrap();
        assert_eq!(version, 1);
        assert_eq!(desc, "initial-schema");

        let (version, desc) = parse_filename("0010-add-users.tql").unwrap();
        assert_eq!(version, 10);
        assert_eq!(desc, "add-users");
    }

    #[test]
    fn test_parse_header_safe() {
        let content = r#"# Migration 0001: initial schema
# Safety: SAFE
# Reason: Initial schema definition
# Rollback: schemas/typedb/migrations/0001-undo-initial-schema.tql
"#;
        let (safety, data_mig, reason) = parse_header(content);
        assert_eq!(safety, Safety::Safe);
        assert!(data_mig.is_none());
        assert_eq!(reason, Some("Initial schema definition".to_string()));
    }

    #[test]
    fn test_parse_header_unsafe() {
        let content = r#"# Migration 0002: add field
# Safety: UNSAFE
# Reason: Adding required field to existing table
# Data-migration: scripts/data-migrations/0002-add-field.sh
# Rollback: schemas/typedb/migrations/0002-undo-add-field.tql
"#;
        let (safety, data_mig, reason) = parse_header(content);
        assert_eq!(safety, Safety::Unsafe);
        assert_eq!(
            data_mig,
            Some("scripts/data-migrations/0002-add-field.sh".to_string())
        );
        assert_eq!(
            reason,
            Some("Adding required field to existing table".to_string())
        );
    }

    #[test]
    fn test_parse_header_missing_safety() {
        let content = r#"# Migration 0001: initial schema
# Reason: Initial schema definition
"#;
        let (safety, _, reason) = parse_header(content);
        assert_eq!(safety, Safety::Safe);
        assert_eq!(reason, Some("Initial schema definition".to_string()));
    }

    #[test]
    fn test_discover_migrations_sorted() {
        let temp_dir = TempDir::new().unwrap();
        let test_dir = temp_dir.path().to_path_buf();

        let files = [
            (
                "0002-second.tql",
                "# Migration 0002: second\n# Safety: SAFE\n",
            ),
            (
                "0001-first.tql",
                "# Migration 0001: first\n# Safety: SAFE\n",
            ),
            (
                "0003-third.tql",
                "# Migration 0003: third\n# Safety: SAFE\n",
            ),
        ];

        for (name, content) in &files {
            let mut file = std::fs::File::create(test_dir.join(name)).unwrap();
            file.write_all(content.as_bytes()).unwrap();
        }

        let migrations = discover_migrations(&test_dir).unwrap();

        assert_eq!(migrations.len(), 3);
        assert_eq!(migrations[0].version, 1);
        assert_eq!(migrations[1].version, 2);
        assert_eq!(migrations[2].version, 3);
    }

    #[test]
    fn test_discover_migrations_sequence_gap() {
        let temp_dir = TempDir::new().unwrap();
        let test_dir = temp_dir.path().to_path_buf();

        let files = [
            (
                "0001-first.tql",
                "# Migration 0001: first\n# Safety: SAFE\n",
            ),
            (
                "0002-second.tql",
                "# Migration 0002: second\n# Safety: SAFE\n",
            ),
            (
                "0004-fourth.tql",
                "# Migration 0004: fourth\n# Safety: SAFE\n",
            ),
        ];

        for (name, content) in &files {
            let mut file = std::fs::File::create(test_dir.join(name)).unwrap();
            file.write_all(content.as_bytes()).unwrap();
        }

        let result = discover_migrations(&test_dir);
        assert!(matches!(
            result,
            Err(MigrateError::SequenceGap {
                expected: 3,
                found: 4
            })
        ));
    }

    #[test]
    fn test_parse_migration_file() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("0001-test-parse.tql");

        let content = r#"# Migration 0001: test migration
# Safety: UNSAFE
# Reason: Testing parse
# Data-migration: scripts/test.sh
# Rollback: rollback.tql

define entity test;
"#;

        let mut file = std::fs::File::create(&test_file).unwrap();
        file.write_all(content.as_bytes()).unwrap();

        let migration = parse_migration_file(&test_file).unwrap();

        assert_eq!(migration.version, 1);
        assert_eq!(migration.description, "test-parse");
        assert_eq!(migration.safety, Safety::Unsafe);
        assert_eq!(
            migration.data_migration,
            Some("scripts/test.sh".to_string())
        );
        assert_eq!(migration.reason, Some("Testing parse".to_string()));
    }

    #[test]
    fn test_parse_migration_file_missing_safety() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("0001-no-safety.tql");

        let content = r#"# Migration 0001: test migration
# Reason: Testing parse without safety header

define entity test;
"#;

        let mut file = std::fs::File::create(&test_file).unwrap();
        file.write_all(content.as_bytes()).unwrap();

        let migration = parse_migration_file(&test_file).unwrap();

        assert_eq!(migration.version, 1);
        assert_eq!(migration.description, "no-safety");
        assert_eq!(migration.safety, Safety::Safe);
        assert_eq!(
            migration.reason,
            Some("Testing parse without safety header".to_string())
        );
    }
}
