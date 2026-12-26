//! Bulk renaming of lecture files to a uniform pattern:
//! `course-lecture-NN.ext` (e.g. `oracle-lecture-01.pdf`).
//!
//! Safety rules:
//! - Dry-run is the default; nothing changes without `--apply`.
//! - Only lecture material (PDF/video/audio/image/document) directly
//!   inside the given folder is renamed — subfolders, code samples,
//!   and archives keep their names.
//! - An existing file is **never** overwritten. Renaming happens in
//!   two phases through temporary names, so even swapping names
//!   (file A wants file B's current name) works without data loss.
//!
//! إعادة تسمية جماعية بنمط `course-lecture-NN.ext`.
//! الوضع الافتراضي معاينة فقط، ولا يُستبدل ملف موجود أبداً.

use crate::scan::FileEntry;
use crate::hash::hash_bytes;
use crate::util::{file_name_str, natural_cmp};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// One planned rename.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePlan {
    pub from: PathBuf,
    pub to: PathBuf,
}

impl RenamePlan {
    pub fn old_name(&self) -> String {
        file_name_str(&self.from)
    }

    pub fn new_name(&self) -> String {
        file_name_str(&self.to)
    }

    /// True when the file already has its target name.
    pub fn is_noop(&self) -> bool {
        self.from == self.to
    }
}

/// Clean a course name for use inside a filename: spaces and
/// underscores become dashes, path separators and characters that are
/// illegal on Windows are dropped, repeated dashes collapse, and
/// Arabic letters are kept as-is. Latin letters are lower-cased.
///
/// تنظيف اسم المادة لاستخدامه داخل اسم ملف، مع الحفاظ على العربية.
pub fn sanitize_course_name(course: &str) -> String {
    let mut out = String::with_capacity(course.len());
    let mut last_was_dash = true; // trims leading dashes too
    for ch in course.trim().chars() {
        match ch {
            ' ' | '_' | '-' | '\t' => {
                if !last_was_dash {
                    out.push('-');
                    last_was_dash = true;
                }
            }
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '.' => {
                // Dropped: illegal or dangerous in filenames.
            }
            _ if ch.is_control() => {}
            _ => {
                for lower in ch.to_lowercase() {
                    out.push(lower);
                }
                last_was_dash = false;
            }
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Build the target filename for lecture `number` (1-based) out of
/// `total`, e.g. `oracle-lecture-03.pdf`. The number is zero-padded
/// to at least two digits, wider when there are 100+ lectures.
pub fn lecture_filename(course: &str, number: usize, total: usize, extension: &str) -> String {
    let width = total.to_string().len().max(2);
    let ext = extension.trim().trim_start_matches('.').to_ascii_lowercase();
    if ext.is_empty() {
        format!("{}-lecture-{:0width$}", course, number, width = width)
    } else {
        format!(
            "{}-lecture-{:0width$}.{}",
            course,
            number,
            ext,
            width = width
        )
    }
}

/// Is this file eligible for bulk renaming? Lecture material only,
/// and only files directly inside the target folder (relative path
/// has a single component).
fn is_eligible(file: &FileEntry) -> bool {
    file.category.is_lecture_material() && file.relative_path.components().count() == 1
}

/// Plan renames for the lecture files directly inside `folder`,
/// sorted naturally by current filename (so `lecture 2` comes before
/// `lecture 10`). `files` is the recursive scan of the folder; files
/// in subfolders are ignored by design.
///
/// تخطيط إعادة التسمية مرتبة ترتيباً طبيعياً.
pub fn plan_renames(folder: &Path, files: &[FileEntry], course: &str) -> Result<Vec<RenamePlan>, String> {
    let clean_course = sanitize_course_name(course);
    if clean_course.is_empty() {
        return Err(
            "اسم المادة فارغ أو غير صالح / Course name is empty or invalid.".to_string(),
        );
    }
    let mut eligible: Vec<&FileEntry> = files.iter().filter(|f| is_eligible(f)).collect();
    eligible.sort_by(|a, b| natural_cmp(&a.name(), &b.name()));

    let total = eligible.len();
    let mut plans = Vec::with_capacity(total);
    let mut seen_targets: HashSet<PathBuf> = HashSet::new();
    for (index, file) in eligible.iter().enumerate() {
        let ext = file.extension.clone().unwrap_or_default();
        let new_name = lecture_filename(&clean_course, index + 1, total, &ext);
        let to = folder.join(&new_name);
        if !seen_targets.insert(to.clone()) {
            return Err(format!(
                "تعارض في الأسماء المستهدفة / Duplicate target name: {}",
                new_name
            ));
        }
        plans.push(RenamePlan {
            from: file.path.clone(),
            to,
        });
    }
    Ok(plans)
}

/// Check a plan for collisions with files that are **not** part of the
/// rename set. Returns a list of human-readable problems; empty means
/// the plan is safe to apply.
pub fn find_collisions(plans: &[RenamePlan]) -> Vec<String> {
    let sources: HashSet<&Path> = plans.iter().map(|p| p.from.as_path()).collect();
    let mut problems = Vec::new();
    for plan in plans {
        if plan.is_noop() {
            continue;
        }
        if plan.to.exists() && !sources.contains(plan.to.as_path()) {
            problems.push(format!(
                "{} ← الاسم المستهدف موجود مسبقاً ولن يُستبدل / target already exists and will not be overwritten: {}",
                plan.old_name(),
                plan.new_name()
            ));
        }
    }
    problems
}

/// Outcome of applying a rename plan.
#[derive(Debug, Default)]
pub struct RenameOutcome {
    pub renamed: Vec<RenamePlan>,
    pub skipped_noop: usize,
    pub errors: Vec<String>,
}

/// Apply a rename plan in two phases (everything to a temporary name
/// first, then to its final name) so name swaps cannot clobber data.
/// Refuses to start when [`find_collisions`] reports any problem.
///
/// تنفيذ إعادة التسمية على مرحلتين حتى لا تضيع أي بيانات.
pub fn apply_renames(plans: &[RenamePlan]) -> RenameOutcome {
    let mut outcome = RenameOutcome::default();
    let collisions = find_collisions(plans);
    if !collisions.is_empty() {
        outcome.errors.extend(collisions);
        return outcome;
    }

    let changing: Vec<&RenamePlan> = plans.iter().filter(|p| !p.is_noop()).collect();
    outcome.skipped_noop = plans.len() - changing.len();

    // Phase 1: move every source to a unique temporary name in the
    // same folder (same filesystem, so renames stay atomic).
    let mut staged: Vec<(PathBuf, &RenamePlan)> = Vec::new();
    for (index, plan) in changing.iter().enumerate() {
        let parent = plan
            .from
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let temp = parent.join(format!(
            ".lecture-organizer-tmp-{}-{}-{:08x}",
            std::process::id(),
            index,
            hash_bytes(plan.from.to_string_lossy().as_bytes()) as u32
        ));
        if temp.exists() {
            outcome.errors.push(format!(
                "الاسم المؤقت موجود مسبقاً / Temporary name already exists: {}",
                temp.display()
            ));
            rollback(&staged, &mut outcome);
            return outcome;
        }
        match fs::rename(&plan.from, &temp) {
            Ok(()) => staged.push((temp, plan)),
            Err(err) => {
                outcome
                    .errors
                    .push(format!("{}: {}", plan.from.display(), err));
                rollback(&staged, &mut outcome);
                return outcome;
            }
        }
    }

    // Phase 2: move each temporary file to its final name. Targets
    // are guaranteed free now: every source has vacated its old name
    // and collisions with outside files were rejected up front.
    for (temp, plan) in staged {
        if plan.to.exists() {
            outcome.errors.push(format!(
                "ظهر ملف بالاسم المستهدف أثناء التنفيذ، تُرك المؤقت كما هو / Target appeared during rename, left staged file: {} -> {}",
                temp.display(),
                plan.to.display()
            ));
            continue;
        }
        match fs::rename(&temp, &plan.to) {
            Ok(()) => outcome.renamed.push((*plan).clone()),
            Err(err) => outcome.errors.push(format!(
                "{} -> {}: {}",
                temp.display(),
                plan.to.display(),
                err
            )),
        }
    }
    outcome
}

/// Best-effort undo of phase 1 after a failure.
fn rollback(staged: &[(PathBuf, &RenamePlan)], outcome: &mut RenameOutcome) {
    for (temp, plan) in staged {
        if let Err(err) = fs::rename(temp, &plan.from) {
            outcome.errors.push(format!(
                "فشل التراجع / Rollback failed for {}: {}",
                plan.from.display(),
                err
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scan_folder;

    #[test]
    fn sanitize_course_names() {
        assert_eq!(sanitize_course_name("Oracle Database"), "oracle-database");
        assert_eq!(sanitize_course_name("  SQL  Basics "), "sql-basics");
        assert_eq!(sanitize_course_name("قواعد البيانات"), "قواعد-البيانات");
        assert_eq!(sanitize_course_name("a/b\\c:d*e"), "abcde");
        assert_eq!(sanitize_course_name("---"), "");
        assert_eq!(sanitize_course_name("C++"), "c++");
    }

    #[test]
    fn lecture_filename_pattern_and_padding() {
        assert_eq!(lecture_filename("oracle", 1, 9, "pdf"), "oracle-lecture-01.pdf");
        assert_eq!(lecture_filename("oracle", 12, 20, "MP4"), "oracle-lecture-12.mp4");
        assert_eq!(
            lecture_filename("oracle", 7, 150, "pdf"),
            "oracle-lecture-007.pdf"
        );
        assert_eq!(lecture_filename("oracle", 3, 5, ""), "oracle-lecture-03");
    }

    fn make_folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-rename-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        // Deliberately unordered, with numbers that need natural sort.
        fs::write(dir.join("lecture 10.pdf"), b"ten").unwrap();
        fs::write(dir.join("lecture 2.pdf"), b"two").unwrap();
        fs::write(dir.join("lecture 1.pdf"), b"one").unwrap();
        fs::write(dir.join("code-sample.sql"), b"select 1;").unwrap();
        fs::write(dir.join("sub/nested.pdf"), b"nested").unwrap();
        dir
    }

    #[test]
    fn plan_uses_natural_sort_and_skips_ineligible() {
        let dir = make_folder("plan");
        let scan = scan_folder(&dir).unwrap();
        let plans = plan_renames(&dir, &scan.files, "Oracle").unwrap();
        let pairs: Vec<(String, String)> = plans
            .iter()
            .map(|p| (p.old_name(), p.new_name()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("lecture 1.pdf".to_string(), "oracle-lecture-01.pdf".to_string()),
                ("lecture 2.pdf".to_string(), "oracle-lecture-02.pdf".to_string()),
                ("lecture 10.pdf".to_string(), "oracle-lecture-03.pdf".to_string()),
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_renames_and_preserves_content() {
        let dir = make_folder("apply");
        let scan = scan_folder(&dir).unwrap();
        let plans = plan_renames(&dir, &scan.files, "oracle").unwrap();
        let outcome = apply_renames(&plans);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.renamed.len(), 3);
        assert_eq!(fs::read(dir.join("oracle-lecture-01.pdf")).unwrap(), b"one");
        assert_eq!(fs::read(dir.join("oracle-lecture-03.pdf")).unwrap(), b"ten");
        // Ineligible files are untouched.
        assert!(dir.join("code-sample.sql").exists());
        assert!(dir.join("sub/nested.pdf").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn already_correct_names_are_noops_and_preserved() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-rename-noop-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("oracle-lecture-01.pdf"), b"precious").unwrap();
        fs::write(dir.join("oracle-lecture-02.pdf"), b"second").unwrap();
        let scan = scan_folder(&dir).unwrap();
        let plans = plan_renames(&dir, &scan.files, "oracle").unwrap();
        assert!(plans.iter().all(|p| p.is_noop()));
        assert!(find_collisions(&plans).is_empty());
        let outcome = apply_renames(&plans);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.renamed.len(), 0);
        assert_eq!(outcome.skipped_noop, 2);
        assert_eq!(
            fs::read(dir.join("oracle-lecture-01.pdf")).unwrap(),
            b"precious"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collision_with_ineligible_file_blocks_apply() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-rename-block-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.pdf"), b"a").unwrap();
        // An archive occupying the target name is not renamed itself.
        fs::write(dir.join("oracle-lecture-01.pdf"), b"archive-in-disguise").unwrap();
        // Rename the archive trick: make target an ineligible category
        // by planning manually.
        let plans = vec![RenamePlan {
            from: dir.join("a.pdf"),
            to: dir.join("oracle-lecture-01.pdf"),
        }];
        let outcome = apply_renames(&plans);
        assert_eq!(outcome.renamed.len(), 0);
        assert!(!outcome.errors.is_empty());
        assert_eq!(fs::read(dir.join("a.pdf")).unwrap(), b"a");
        assert_eq!(
            fs::read(dir.join("oracle-lecture-01.pdf")).unwrap(),
            b"archive-in-disguise"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_course_name_is_rejected() {
        let dir = make_folder("empty");
        let scan = scan_folder(&dir).unwrap();
        assert!(plan_renames(&dir, &scan.files, " /// ").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
