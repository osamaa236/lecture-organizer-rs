//! Recursive folder scanning.
//!
//! فحص المجلدات بشكل متكرر وجمع إحصائيات الملفات حسب النوع.

use crate::classify::{classify_path, Category};
use crate::util::{
    extension_lower, file_name_str, human_size, natural_cmp, natural_sort, pad_right, percent,
    relative_display,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One file found during a scan.
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// Full path to the file.
    pub path: PathBuf,
    /// Path relative to the scanned root.
    pub relative_path: PathBuf,
    /// Size in bytes.
    pub size: u64,
    /// Category derived from the extension.
    pub category: Category,
    /// Lower-cased extension, if any.
    pub extension: Option<String>,
}

impl FileEntry {
    /// Just the file name, e.g. `lecture-01.pdf`.
    pub fn name(&self) -> String {
        file_name_str(&self.path)
    }

    /// Relative path with forward slashes, e.g. `week1/lecture-01.pdf`.
    pub fn relative_display(&self) -> String {
        relative_display(&self.relative_path)
    }

    /// The subfolder (relative to the root) containing this file,
    /// or `"."` for files sitting directly in the root.
    pub fn parent_display(&self) -> String {
        match self.relative_path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => relative_display(parent),
            _ => ".".to_string(),
        }
    }

    /// Human-readable size, e.g. `12.40 MB`.
    pub fn human_size(&self) -> String {
        human_size(self.size)
    }
}

/// The result of scanning a folder tree.
#[derive(Debug, Clone)]
pub struct ScanResult {
    /// The folder that was scanned.
    pub root: PathBuf,
    /// Every regular file found, sorted naturally by relative path.
    pub files: Vec<FileEntry>,
    /// Number of directories visited (including the root itself).
    pub dir_count: usize,
    /// Paths that could not be read, with the reason.
    pub skipped: Vec<String>,
}

impl ScanResult {
    /// Total size of all files in bytes.
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Number of files found.
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// File count per category (only categories that occur).
    pub fn count_by_category(&self) -> BTreeMap<Category, usize> {
        let mut map = BTreeMap::new();
        for file in &self.files {
            *map.entry(file.category).or_insert(0) += 1;
        }
        map
    }

    /// Total bytes per category (only categories that occur).
    pub fn size_by_category(&self) -> BTreeMap<Category, u64> {
        let mut map = BTreeMap::new();
        for file in &self.files {
            *map.entry(file.category).or_insert(0) += file.size;
        }
        map
    }

    /// Files of one category, in scan (natural) order.
    pub fn files_in_category(&self, category: Category) -> Vec<&FileEntry> {
        self.files
            .iter()
            .filter(|f| f.category == category)
            .collect()
    }

    /// The `n` largest files, biggest first. Ties break by natural
    /// path order so the output is stable between runs.
    ///
    /// أكبر `n` ملفات، الأكبر أولاً.
    pub fn largest(&self, n: usize) -> Vec<&FileEntry> {
        let mut sorted: Vec<&FileEntry> = self.files.iter().collect();
        sorted.sort_by(|a, b| {
            b.size
                .cmp(&a.size)
                .then_with(|| natural_cmp(&a.relative_display(), &b.relative_display()))
        });
        sorted.truncate(n);
        sorted
    }

    /// Distinct subfolders that contain files, in natural order.
    pub fn subfolders(&self) -> Vec<String> {
        let mut folders: Vec<String> = self.files.iter().map(|f| f.parent_display()).collect();
        natural_sort(&mut folders);
        folders.dedup();
        folders
    }
}

/// Recursively scan `root` and collect every regular file under it.
///
/// Symbolic links are not followed (a link loop can never hang the
/// scan); unreadable entries are collected in `skipped` instead of
/// aborting the whole scan.
///
/// فحص متكرر لمجلد وجمع كل الملفات تحته. لا تُتَّبع الروابط الرمزية،
/// والملفات غير القابلة للقراءة تُسجَّل بدل إيقاف الفحص كله.
pub fn scan_folder(root: &Path) -> Result<ScanResult, String> {
    if !root.exists() {
        return Err(format!(
            "المجلد غير موجود / Folder does not exist: {}",
            root.display()
        ));
    }
    if !root.is_dir() {
        return Err(format!(
            "المسار ليس مجلداً / Path is not a folder: {}",
            root.display()
        ));
    }

    let mut files: Vec<FileEntry> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut dir_count = 0usize;
    // Explicit stack instead of recursion: deep trees cannot overflow
    // the call stack.
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        dir_count += 1;
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                skipped.push(format!("{}: {}", dir.display(), err));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    skipped.push(format!("{}: {}", dir.display(), err));
                    continue;
                }
            };
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(err) => {
                    skipped.push(format!("{}: {}", path.display(), err));
                    continue;
                }
            };
            if file_type.is_symlink() {
                // Never follow links: avoids cycles and double-counting.
                continue;
            }
            if file_type.is_dir() {
                stack.push(path);
            } else if file_type.is_file() {
                let size = match entry.metadata() {
                    Ok(meta) => meta.len(),
                    Err(err) => {
                        skipped.push(format!("{}: {}", path.display(), err));
                        continue;
                    }
                };
                let relative_path = path
                    .strip_prefix(root)
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|_| path.clone());
                files.push(FileEntry {
                    category: classify_path(&path),
                    extension: extension_lower(&path),
                    path,
                    relative_path,
                    size,
                });
            }
        }
    }

    files.sort_by(|a, b| natural_cmp(&a.relative_display(), &b.relative_display()));

    Ok(ScanResult {
        root: root.to_path_buf(),
        files,
        dir_count,
        skipped,
    })
}

/// Print the bilingual summary table for a scan: totals first, then a
/// per-category breakdown with counts, sizes, and share of the total.
///
/// طباعة ملخص ثنائي اللغة: الإجماليات ثم التفصيل حسب النوع.
pub fn print_summary(scan: &ScanResult) {
    let total = scan.total_size();
    println!("📂 المجلد / Folder: {}", scan.root.display());
    println!(
        "📄 الملفات / Files: {}   🗂️ المجلدات / Folders: {}   💾 الحجم الكلي / Total size: {} ({})",
        scan.file_count(),
        scan.dir_count,
        human_size(total),
        crate::util::format_number(total)
    );
    if scan.files.is_empty() {
        println!("⚠️  المجلد فارغ — لا توجد ملفات / The folder is empty — no files found.");
        return;
    }
    println!();
    println!(
        "{:<28} {:>8} {:>14} {:>8}",
        "النوع / Type", "العدد", "الحجم / Size", "النسبة"
    );
    println!("{}", "-".repeat(62));
    let counts = scan.count_by_category();
    let sizes = scan.size_by_category();
    for category in Category::all() {
        if let Some(count) = counts.get(&category) {
            let size = sizes.get(&category).copied().unwrap_or(0);
            println!(
                "{} {:>8} {:>14} {:>8}",
                pad_right(
                    &format!("{} {}", category.icon(), category.label_bilingual()),
                    28
                ),
                count,
                human_size(size),
                percent(size, total)
            );
        }
    }
    println!("{}", "-".repeat(62));
    println!(
        "{:<28} {:>8} {:>14} {:>8}",
        "المجموع / Total",
        scan.file_count(),
        human_size(total),
        "100.0%"
    );
    if !scan.skipped.is_empty() {
        println!();
        println!(
            "⚠️  تم تخطي {} عنصراً لا يمكن قراءته / Skipped {} unreadable item(s):",
            scan.skipped.len(),
            scan.skipped.len()
        );
        for item in &scan.skipped {
            println!("   - {}", item);
        }
    }
}

/// Print every file in the scan, grouped by subfolder.
pub fn print_file_list(scan: &ScanResult) {
    let mut current_folder = String::new();
    for file in &scan.files {
        let folder = file.parent_display();
        if folder != current_folder {
            current_folder = folder.clone();
            if folder == "." {
                println!("\n📁 (المجلد الرئيسي / root)");
            } else {
                println!("\n📁 {}/", folder);
            }
        }
        println!(
            "   {} {:<50} {:>12}",
            file.category.icon(),
            crate::util::truncate_chars(&file.name(), 50),
            file.human_size()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_temp_tree(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-scan-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("week1")).unwrap();
        fs::create_dir_all(dir.join("week2/videos")).unwrap();
        let write = |rel: &str, bytes: usize| {
            let mut f = fs::File::create(dir.join(rel)).unwrap();
            f.write_all(&vec![b'x'; bytes]).unwrap();
        };
        write("intro.pdf", 1000);
        write("week1/lecture-1.mp4", 5000);
        write("week1/lecture-2.mp4", 3000);
        write("week2/notes.txt", 200);
        write("week2/videos/demo.mp4", 9000);
        write("week2/slide.png", 400);
        dir
    }

    #[test]
    fn scan_finds_files_recursively() {
        let dir = make_temp_tree("recursive");
        let scan = scan_folder(&dir).unwrap();
        assert_eq!(scan.file_count(), 6);
        assert_eq!(scan.total_size(), 1000 + 5000 + 3000 + 200 + 9000 + 400);
        assert!(scan.dir_count >= 4);
        assert!(scan.skipped.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_aggregates_by_category() {
        let dir = make_temp_tree("aggregate");
        let scan = scan_folder(&dir).unwrap();
        let counts = scan.count_by_category();
        assert_eq!(counts.get(&Category::Video), Some(&3));
        assert_eq!(counts.get(&Category::Pdf), Some(&1));
        assert_eq!(counts.get(&Category::Doc), Some(&1));
        assert_eq!(counts.get(&Category::Image), Some(&1));
        let sizes = scan.size_by_category();
        assert_eq!(sizes.get(&Category::Video), Some(&17000));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn largest_returns_biggest_first() {
        let dir = make_temp_tree("largest");
        let scan = scan_folder(&dir).unwrap();
        let top = scan.largest(2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].size, 9000);
        assert_eq!(top[1].size, 5000);
        assert_eq!(scan.largest(0).len(), 0);
        assert_eq!(scan.largest(100).len(), 6);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_rejects_missing_and_file_paths() {
        assert!(scan_folder(Path::new("/definitely/not/here-lecture-organizer")).is_err());
        let dir = make_temp_tree("notdir");
        assert!(scan_folder(&dir.join("intro.pdf")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn relative_paths_use_forward_slashes() {
        let dir = make_temp_tree("relative");
        let scan = scan_folder(&dir).unwrap();
        let demo = scan
            .files
            .iter()
            .find(|f| f.name() == "demo.mp4")
            .unwrap();
        assert_eq!(demo.relative_display(), "week2/videos/demo.mp4");
        assert_eq!(demo.parent_display(), "week2/videos");
        let _ = fs::remove_dir_all(&dir);
    }
}
