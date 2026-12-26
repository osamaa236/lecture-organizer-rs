//! Backup manifests: a plain-text inventory of a folder with a
//! checksum per file, plus verification against the live folder.
//!
//! Format (UTF-8 text, one file per line, tab-separated):
//!
//! ```text
//! # lecture-organizer manifest v1
//! # root: /home/osama/lectures/oracle
//! # files: 3
//! <fnv1a-hex>\t<size-bytes>\t<relative/path>
//! ```
//!
//! The relative path comes last so filenames containing spaces need
//! no quoting; tabs, newlines, and backslashes inside a path are
//! backslash-escaped.
//!
//! ملف جرد للنسخ الاحتياطي: مسار نسبي وحجم وبصمة لكل ملف،
//! مع التحقق من المفقود والمتغيّر والزائد.

use crate::hash::{hash_bytes_hex, hash_file_hex};
use crate::scan::{scan_folder, ScanResult};
use crate::util::{ensure_parent_dir, human_size};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// One line of a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    pub relative_path: String,
    pub size: u64,
    pub hash_hex: String,
}

/// Escape a relative path for storage in a manifest line.
fn escape_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for ch in path.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

/// Reverse [`escape_path`]. Unknown escapes keep the escaped char.
fn unescape_path(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Build manifest entries for a scan, hashing every file. Files that
/// cannot be read are returned as error strings alongside the entries
/// that succeeded, so one bad file does not lose the whole manifest.
pub fn build_entries(scan: &ScanResult) -> (Vec<ManifestEntry>, Vec<String>) {
    let mut entries = Vec::with_capacity(scan.files.len());
    let mut errors = Vec::new();
    for file in &scan.files {
        match hash_file_hex(&file.path) {
            Ok(hash_hex) => entries.push(ManifestEntry {
                relative_path: file.relative_display(),
                size: file.size,
                hash_hex,
            }),
            Err(err) => errors.push(format!("{}: {}", file.path.display(), err)),
        }
    }
    (entries, errors)
}

/// Serialize entries to manifest text (header + one line per file).
pub fn render_manifest(root: &Path, entries: &[ManifestEntry]) -> String {
    let total: u64 = entries.iter().map(|e| e.size).sum();
    let mut out = String::new();
    out.push_str("# lecture-organizer manifest v1\n");
    out.push_str("# منظم المحاضرات — ملف جرد النسخة الاحتياطية / backup manifest\n");
    out.push_str(&format!("# root: {}\n", root.display()));
    out.push_str(&format!("# files: {}\n", entries.len()));
    out.push_str(&format!("# total-bytes: {}\n", total));
    out.push_str("# format: <fnv1a-hex>\\t<size-bytes>\\t<relative-path>\n");
    let mut body = String::new();
    for entry in entries {
        body.push_str(&format!(
            "{}\t{}\t{}\n",
            entry.hash_hex,
            entry.size,
            escape_path(&entry.relative_path)
        ));
    }
    // A fingerprint of the entry list itself, so two manifests can be
    // compared at a glance without diffing every line.
    out.push_str(&format!(
        "# manifest-id: {}\n",
        hash_bytes_hex(body.as_bytes())
    ));
    out.push_str(&body);
    out
}

/// Parse manifest text back into entries. Comment (`#`) and blank
/// lines are ignored; malformed lines are an error naming the line.
pub fn parse_manifest(content: &str) -> Result<Vec<ManifestEntry>, String> {
    let mut entries = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let (hash_hex, size_text, path_text) =
            match (parts.next(), parts.next(), parts.next()) {
                (Some(h), Some(s), Some(p)) => (h, s, p),
                _ => {
                    return Err(format!(
                        "سطر غير صالح في ملف الجرد / Malformed manifest line {}: {}",
                        index + 1,
                        line
                    ))
                }
            };
        let size: u64 = size_text.trim().parse().map_err(|_| {
            format!(
                "حجم غير صالح في السطر {} / Invalid size on manifest line {}: {}",
                index + 1,
                index + 1,
                size_text
            )
        })?;
        entries.push(ManifestEntry {
            relative_path: unescape_path(path_text),
            size,
            hash_hex: hash_hex.trim().to_ascii_lowercase(),
        });
    }
    Ok(entries)
}

/// Scan `root`, hash everything, and write the manifest to `out_path`.
/// Returns `(entries_written, read_errors)`.
///
/// إنشاء ملف الجرد لمجلد وكتابته.
pub fn write_manifest(root: &Path, out_path: &Path) -> Result<(usize, Vec<String>), String> {
    let scan = scan_folder(root)?;
    let (entries, errors) = build_entries(&scan);
    ensure_parent_dir(out_path)
        .map_err(|e| format!("تعذّر إنشاء مجلد الإخراج / Cannot create output folder: {}", e))?;
    fs::write(out_path, render_manifest(root, &entries)).map_err(|e| {
        format!(
            "تعذّرت كتابة ملف الجرد / Cannot write manifest {}: {}",
            out_path.display(),
            e
        )
    })?;
    Ok((entries.len(), errors))
}

/// Outcome of verifying a folder against a manifest.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    /// Files present with matching size and checksum.
    pub ok: Vec<String>,
    /// In the manifest but not on disk.
    pub missing: Vec<String>,
    /// On disk but size or checksum differs from the manifest.
    pub changed: Vec<String>,
    /// On disk but not in the manifest.
    pub extra: Vec<String>,
}

impl VerifyReport {
    /// True when the folder matches the manifest exactly.
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty() && self.changed.is_empty() && self.extra.is_empty()
    }

    /// Total problems found (missing + changed + extra).
    pub fn problem_count(&self) -> usize {
        self.missing.len() + self.changed.len() + self.extra.len()
    }
}

/// Verify `root` against the manifest at `manifest_path`:
/// every manifest entry must exist with the same size and checksum,
/// and every file on disk must be listed.
///
/// التحقق من مجلد مقابل ملف الجرد: مفقود، متغيّر، زائد.
pub fn verify_manifest(root: &Path, manifest_path: &Path) -> Result<VerifyReport, String> {
    let content = fs::read_to_string(manifest_path).map_err(|e| {
        format!(
            "تعذّرت قراءة ملف الجرد / Cannot read manifest {}: {}",
            manifest_path.display(),
            e
        )
    })?;
    let expected = parse_manifest(&content)?;
    let scan = scan_folder(root)?;

    let mut on_disk: BTreeMap<String, (u64, std::path::PathBuf)> = BTreeMap::new();
    for file in &scan.files {
        on_disk.insert(file.relative_display(), (file.size, file.path.clone()));
    }

    let mut report = VerifyReport::default();
    let mut expected_paths: std::collections::HashSet<String> = Default::default();
    for entry in &expected {
        expected_paths.insert(entry.relative_path.clone());
        match on_disk.get(&entry.relative_path) {
            None => report.missing.push(entry.relative_path.clone()),
            Some((size, path)) => {
                if *size != entry.size {
                    report.changed.push(format!(
                        "{} (الحجم: {} ← {} / size: {} -> {})",
                        entry.relative_path,
                        human_size(entry.size),
                        human_size(*size),
                        entry.size,
                        size
                    ));
                } else {
                    match hash_file_hex(path) {
                        Ok(actual) if actual == entry.hash_hex => {
                            report.ok.push(entry.relative_path.clone())
                        }
                        Ok(_) => report.changed.push(format!(
                            "{} (البصمة مختلفة / checksum differs)",
                            entry.relative_path
                        )),
                        Err(err) => report.changed.push(format!(
                            "{} (تعذّرت القراءة / unreadable: {})",
                            entry.relative_path, err
                        )),
                    }
                }
            }
        }
    }
    for path in on_disk.keys() {
        if !expected_paths.contains(path) {
            report.extra.push(path.clone());
        }
    }
    Ok(report)
}

/// Print a bilingual verification report.
pub fn print_verify_report(report: &VerifyReport) {
    println!(
        "✅ سليمة / OK: {}   ❌ مفقودة / Missing: {}   ⚠️ متغيّرة / Changed: {}   ➕ زائدة / Extra: {}",
        report.ok.len(),
        report.missing.len(),
        report.changed.len(),
        report.extra.len()
    );
    for (title, items) in [
        ("❌ ملفات مفقودة / Missing files:", &report.missing),
        ("⚠️ ملفات متغيّرة / Changed files:", &report.changed),
        ("➕ ملفات زائدة غير مسجلة / Extra files not in manifest:", &report.extra),
    ] {
        if !items.is_empty() {
            println!("\n{}", title);
            for item in items {
                println!("   - {}", item);
            }
        }
    }
    if report.is_clean() {
        println!("\n🎉 المجلد مطابق تماماً لملف الجرد / The folder matches the manifest exactly.");
    } else {
        println!(
            "\n⚠️ وُجدت {} مشكلة / {} problem(s) found.",
            report.problem_count(),
            report.problem_count()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn make_folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-manifest-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("week 1")).unwrap();
        fs::write(dir.join("intro.pdf"), b"introduction").unwrap();
        fs::write(dir.join("week 1/محاضرة أولى.mp4"), vec![3u8; 5000]).unwrap();
        fs::write(dir.join("notes.txt"), b"some notes").unwrap();
        dir
    }

    #[test]
    fn manifest_round_trip() {
        let dir = make_folder("roundtrip");
        let manifest_path = dir.join("backup.manifest");
        // Write the manifest outside the scanned tree would be ideal;
        // here it lands inside, so write it after scanning via the
        // low-level API to keep the round-trip exact.
        let scan = scan_folder(&dir).unwrap();
        let (entries, errors) = build_entries(&scan);
        assert!(errors.is_empty());
        assert_eq!(entries.len(), 3);
        let text = render_manifest(&dir, &entries);
        let parsed = parse_manifest(&text).unwrap();
        assert_eq!(parsed, entries);
        // Arabic names and spaces survive the round-trip.
        assert!(parsed
            .iter()
            .any(|e| e.relative_path == "week 1/محاضرة أولى.mp4"));
        let _ = fs::remove_file(&manifest_path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_clean_then_detects_changes() {
        let dir = make_folder("verify");
        let manifest_path = std::env::temp_dir().join(format!(
            "lecture-organizer-manifest-file-{}.txt",
            std::process::id()
        ));
        let (written, errors) = write_manifest(&dir, &manifest_path).unwrap();
        assert_eq!(written, 3);
        assert!(errors.is_empty());

        let clean = verify_manifest(&dir, &manifest_path).unwrap();
        assert!(clean.is_clean(), "{:?}", clean);
        assert_eq!(clean.ok.len(), 3);

        // Change one file (same length, different bytes), delete one,
        // and add a new one.
        fs::write(dir.join("notes.txt"), b"some NOTEZ").unwrap();
        fs::remove_file(dir.join("intro.pdf")).unwrap();
        fs::write(dir.join("surprise.pdf"), b"new").unwrap();

        let dirty = verify_manifest(&dir, &manifest_path).unwrap();
        assert!(!dirty.is_clean());
        assert_eq!(dirty.missing, vec!["intro.pdf".to_string()]);
        assert_eq!(dirty.extra, vec!["surprise.pdf".to_string()]);
        assert_eq!(dirty.changed.len(), 1);
        assert!(dirty.changed[0].contains("notes.txt"));
        assert_eq!(dirty.problem_count(), 3);

        let _ = fs::remove_file(&manifest_path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_rejects_malformed_lines() {
        assert!(parse_manifest("not-a-valid-line\n").is_err());
        assert!(parse_manifest("abc\tnotanumber\tfile.pdf\n").is_err());
        // Comments and blanks are fine.
        assert_eq!(parse_manifest("# header\n\n").unwrap().len(), 0);
    }

    #[test]
    fn path_escaping_round_trips() {
        for path in ["plain/file.pdf", "with space.txt", "tab\tname.pdf", "back\\slash.pdf"] {
            assert_eq!(unescape_path(&escape_path(path)), path);
        }
    }
}
