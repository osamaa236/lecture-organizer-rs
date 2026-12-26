//! Duplicate-file detection.
//!
//! Two files are duplicates only when they have the same size **and**
//! the same content hash. Grouping by size first means the (relatively
//! expensive) hashing step runs only on files that could possibly be
//! identical — unique-sized files are never read at all.
//!
//! كشف الملفات المكررة: نفس الحجم ونفس بصمة المحتوى معاً.
//! التجميع بالحجم أولاً يوفّر قراءة الملفات فريدة الحجم.

use crate::hash::hash_file;
use crate::scan::FileEntry;
use crate::util::{human_size, natural_cmp};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// A set of files with identical size and content.
#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    /// Size of each file in the group, in bytes.
    pub size: u64,
    /// FNV-1a hex checksum shared by every file in the group.
    pub hash_hex: String,
    /// The duplicate files, shallowest first then natural path order.
    /// The first entry is
    /// the one kept by `--delete-keep-first`.
    pub files: Vec<PathBuf>,
}

impl DuplicateGroup {
    /// How many redundant copies exist beyond the first.
    pub fn redundant_copies(&self) -> usize {
        self.files.len().saturating_sub(1)
    }

    /// Bytes that would be freed by keeping only the first copy.
    pub fn wasted_bytes(&self) -> u64 {
        self.size * self.redundant_copies() as u64
    }

    /// Human-readable wasted space for this group.
    pub fn wasted_human(&self) -> String {
        human_size(self.wasted_bytes())
    }
}

/// Result of a duplicate scan, including any files that could not be
/// hashed (reported, never silently ignored).
#[derive(Debug, Default)]
pub struct DedupReport {
    pub groups: Vec<DuplicateGroup>,
    pub errors: Vec<String>,
}

impl DedupReport {
    /// Total bytes wasted across all groups.
    pub fn total_wasted(&self) -> u64 {
        self.groups.iter().map(|g| g.wasted_bytes()).sum()
    }

    /// Total redundant copies across all groups.
    pub fn total_redundant(&self) -> usize {
        self.groups.iter().map(|g| g.redundant_copies()).sum()
    }
}

/// Find duplicate files among `files`.
///
/// Empty files are ignored: every empty file is trivially "identical"
/// and reporting them only adds noise. Groups are sorted by wasted
/// space, largest first.
///
/// إيجاد الملفات المكررة. الملفات الفارغة تُتجاهل.
pub fn find_duplicates(files: &[FileEntry]) -> DedupReport {
    // Step 1: group by size. Only same-size files can be duplicates.
    let mut by_size: BTreeMap<u64, Vec<&FileEntry>> = BTreeMap::new();
    for file in files {
        if file.size == 0 {
            continue;
        }
        by_size.entry(file.size).or_default().push(file);
    }

    let mut report = DedupReport::default();

    // Step 2: within each size group, group by content hash.
    for (size, same_size) in by_size {
        if same_size.len() < 2 {
            continue;
        }
        let mut by_hash: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
        for file in same_size {
            match hash_file(&file.path) {
                Ok(hash) => by_hash.entry(hash).or_default().push(file.path.clone()),
                Err(err) => report
                    .errors
                    .push(format!("{}: {}", file.path.display(), err)),
            }
        }
        for (hash, mut paths) in by_hash {
            if paths.len() >= 2 {
                // Keep the shallowest copy (usually the original in the
                // course root), then natural path order.
                paths.sort_by(|a, b| {
                    a.components()
                        .count()
                        .cmp(&b.components().count())
                        .then_with(|| {
                            natural_cmp(&a.to_string_lossy(), &b.to_string_lossy())
                        })
                });
                report.groups.push(DuplicateGroup {
                    size,
                    hash_hex: format!("{:016x}", hash),
                    files: paths,
                });
            }
        }
    }

    report.groups.sort_by(|a, b| {
        b.wasted_bytes()
            .cmp(&a.wasted_bytes())
            .then_with(|| b.size.cmp(&a.size))
    });
    report
}

/// Print the bilingual duplicate report (dry-run: deletes nothing).
pub fn print_report(report: &DedupReport) {
    if report.groups.is_empty() {
        println!("✅ لا توجد ملفات مكررة / No duplicate files found.");
    } else {
        println!(
            "🔁 وُجدت {} مجموعة مكررة ({} نسخة زائدة) تهدر {}",
            report.groups.len(),
            report.total_redundant(),
            human_size(report.total_wasted())
        );
        println!(
            "   Found {} duplicate group(s), {} redundant copy/copies, wasting {}.",
            report.groups.len(),
            report.total_redundant(),
            human_size(report.total_wasted())
        );
        for (index, group) in report.groups.iter().enumerate() {
            println!();
            println!(
                "— مجموعة {} / Group {}: {} × {} نسخ، بصمة {}، هدر {}",
                index + 1,
                index + 1,
                human_size(group.size),
                group.files.len(),
                group.hash_hex,
                group.wasted_human()
            );
            for (i, path) in group.files.iter().enumerate() {
                let marker = if i == 0 { "✅ يُحتفظ به / keep  " } else { "🗑️  زائد / extra    " };
                println!("   {} {}", marker, path.display());
            }
        }
        println!();
        println!(
            "💾 إجمالي المساحة المهدرة / Total wasted space: {}",
            human_size(report.total_wasted())
        );
    }
    if !report.errors.is_empty() {
        println!();
        println!(
            "⚠️  تعذّرت قراءة {} ملفاً / Could not read {} file(s):",
            report.errors.len(),
            report.errors.len()
        );
        for error in &report.errors {
            println!("   - {}", error);
        }
    }
}

/// Delete every copy except the first in each group.
///
/// The caller is responsible for asking the user first — this function
/// performs the deletion immediately and reports exactly what happened:
/// `(deleted_paths, error_messages)`.
///
/// حذف كل النسخ عدا الأولى. على المستدعي سؤال المستخدم أولاً.
pub fn delete_keep_first(groups: &[DuplicateGroup]) -> (Vec<PathBuf>, Vec<String>) {
    let mut deleted = Vec::new();
    let mut errors = Vec::new();
    for group in groups {
        for path in group.files.iter().skip(1) {
            match fs::remove_file(path) {
                Ok(()) => deleted.push(path.clone()),
                Err(err) => errors.push(format!("{}: {}", path.display(), err)),
            }
        }
    }
    (deleted, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scan_folder;
    use std::io::Write;
    use std::path::Path;

    fn make_tree(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-dedup-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("copy")).unwrap();
        let write = |rel: &str, content: &[u8]| {
            let mut f = fs::File::create(dir.join(rel)).unwrap();
            f.write_all(content).unwrap();
        };
        // A true duplicate pair (same size, same content).
        write("lecture-1.pdf", b"same lecture content, 12345");
        write("copy/lecture-1-copy.pdf", b"same lecture content, 12345");
        // Same size, different content: NOT a duplicate.
        write("other.pdf", b"diff lecture content, 12345");
        // Unique size: never even hashed.
        write("unique.mp4", b"a much longer unique video file content here");
        // Empty files are ignored even though they "match".
        write("empty-a.txt", b"");
        write("empty-b.txt", b"");
        dir
    }

    #[test]
    fn finds_only_true_duplicates() {
        let dir = make_tree("true");
        let scan = scan_folder(&dir).unwrap();
        let report = find_duplicates(&scan.files);
        assert_eq!(report.groups.len(), 1);
        let group = &report.groups[0];
        assert_eq!(group.files.len(), 2);
        assert_eq!(group.redundant_copies(), 1);
        assert_eq!(group.wasted_bytes(), group.size);
        assert_eq!(report.total_redundant(), 1);
        // The copy in the root is kept, not the one in copy/.
        assert!(group.files[0].ends_with("lecture-1.pdf"));
        assert!(report.errors.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn same_size_different_content_is_not_duplicate() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-dedup-diff-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.bin"), b"aaaa").unwrap();
        fs::write(dir.join("b.bin"), b"bbbb").unwrap();
        let scan = scan_folder(&dir).unwrap();
        let report = find_duplicates(&scan.files);
        assert!(report.groups.is_empty());
        assert_eq!(report.total_wasted(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn triple_copy_wastes_two_sizes() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-dedup-triple-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for name in ["one.mp3", "two.mp3", "three.mp3"] {
            fs::write(dir.join(name), vec![9u8; 2048]).unwrap();
        }
        let scan = scan_folder(&dir).unwrap();
        let report = find_duplicates(&scan.files);
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].wasted_bytes(), 4096);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_keep_first_removes_only_extras() {
        let dir = make_tree("delete");
        let scan = scan_folder(&dir).unwrap();
        let report = find_duplicates(&scan.files);
        let (deleted, errors) = delete_keep_first(&report.groups);
        assert_eq!(deleted.len(), 1);
        assert!(errors.is_empty());
        // Exactly one of the pair survives, and it is the first listed.
        let keeper = &report.groups[0].files[0];
        assert!(Path::new(keeper).exists());
        assert!(!deleted[0].exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
