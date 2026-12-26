//! منظم المحاضرات — Lecture Organizer
//!
//! A zero-dependency Rust CLI for organizing lecture files: scan and
//! classify a course folder, find duplicates, search filenames with
//! Arabic-aware normalization, generate Markdown/HTML indexes, bulk
//! rename lectures, list the largest files, and write/verify backup
//! manifests. Arabic first, English second, in every message.
//!
//! أداة سطر أوامر لتنظيم ملفات المحاضرات، مكتوبة بـ Rust دون أي
//! مكتبات خارجية. العربية أولاً ثم الإنجليزية في كل الرسائل.

mod classify;
mod dedup;
mod hash;
mod manifest;
mod rename;
mod report;
mod scan;
mod search;
mod util;

use std::env;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("❌ خطأ / Error: {}", message);
            ExitCode::FAILURE
        }
    }
}

/// Dispatch on the first argument. With no arguments (or `help`),
/// print the bilingual help text.
fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first() else {
        print_help();
        return Ok(());
    };
    let rest = &args[1..];
    match command.as_str() {
        "help" | "--help" | "-h" | "مساعدة" => {
            print_help();
            Ok(())
        }
        "version" | "--version" | "-V" => {
            println!("منظم المحاضرات / Lecture Organizer v{}", VERSION);
            Ok(())
        }
        "scan" => cmd_scan(rest),
        "duplicates" | "dup" | "dups" => cmd_duplicates(rest),
        "search" => cmd_search(rest),
        "report" => cmd_report(rest),
        "rename" => cmd_rename(rest),
        "largest" => cmd_largest(rest),
        "manifest" => cmd_manifest(rest),
        "verify" => cmd_verify(rest),
        other => Err(format!(
            "أمر غير معروف: «{}» — جرّب `lecture-organizer help`\n   Unknown command: '{}' — try `lecture-organizer help`",
            other, other
        )),
    }
}

/// Split arguments into positionals and `--flag value` / `--flag`
/// options. Unknown flags are an error, never silently ignored.
struct ParsedArgs {
    positional: Vec<String>,
    /// Flags that take a value, e.g. `--course oracle`.
    values: Vec<(String, String)>,
    /// Boolean flags, e.g. `--apply`.
    switches: Vec<String>,
}

impl ParsedArgs {
    fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|n| n == name)
    }
}

fn parse_args(
    args: &[String],
    value_flags: &[&str],
    switch_flags: &[&str],
) -> Result<ParsedArgs, String> {
    let mut parsed = ParsedArgs {
        positional: Vec::new(),
        values: Vec::new(),
        switches: Vec::new(),
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if let Some(flag) = arg.strip_prefix("--") {
            // Support both `--course oracle` and `--course=oracle`.
            let (name, inline_value) = match flag.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (flag, None),
            };
            if value_flags.contains(&name) {
                let value = match inline_value {
                    Some(value) => value,
                    None => {
                        i += 1;
                        args.get(i).cloned().ok_or_else(|| {
                            format!(
                                "الخيار --{} يحتاج قيمة / Option --{} needs a value",
                                name, name
                            )
                        })?
                    }
                };
                parsed.values.push((name.to_string(), value));
            } else if switch_flags.contains(&name) {
                if inline_value.is_some() {
                    return Err(format!(
                        "الخيار --{} لا يأخذ قيمة / Option --{} takes no value",
                        name, name
                    ));
                }
                parsed.switches.push(name.to_string());
            } else {
                return Err(format!(
                    "خيار غير معروف: --{} / Unknown option: --{}",
                    name, name
                ));
            }
        } else {
            parsed.positional.push(arg.clone());
        }
        i += 1;
    }
    Ok(parsed)
}

/// The folder argument shared by most commands, with a friendly
/// bilingual error when it is missing.
fn require_folder(parsed: &ParsedArgs, usage: &str) -> Result<PathBuf, String> {
    parsed.positional.first().map(PathBuf::from).ok_or_else(|| {
        format!(
            "ينقص اسم المجلد / Missing folder argument.\n   الاستخدام / Usage: {}",
            usage
        )
    })
}

/// `scan <folder> [--files]` — recursive summary by type.
fn cmd_scan(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &[], &["files"])?;
    let folder = require_folder(&parsed, "lecture-organizer scan <folder> [--files]")?;
    let result = scan::scan_folder(&folder)?;
    scan::print_summary(&result);
    if parsed.has("files") && !result.files.is_empty() {
        println!("\n📋 كل الملفات / All files:");
        scan::print_file_list(&result);
    }
    Ok(())
}

/// `duplicates <folder> [--delete-keep-first]` — report by default;
/// deletion only after an explicit flag AND a typed confirmation.
fn cmd_duplicates(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &[], &["delete-keep-first"])?;
    let folder = require_folder(
        &parsed,
        "lecture-organizer duplicates <folder> [--delete-keep-first]",
    )?;
    let result = scan::scan_folder(&folder)?;
    println!(
        "🔍 فحص التكرار في {} ملفاً / Checking {} file(s) for duplicates…",
        result.file_count(),
        result.file_count()
    );
    let report = dedup::find_duplicates(&result.files);
    dedup::print_report(&report);

    if !parsed.has("delete-keep-first") {
        if !report.groups.is_empty() {
            println!();
            println!(
                "ℹ️  هذا تقرير فقط ولم يُحذف شيء. للحذف مع إبقاء أول نسخة:\n   \
                 This is a report only — nothing was deleted. To delete extras:\n   \
                 lecture-organizer duplicates {} --delete-keep-first",
                folder.display()
            );
        }
        return Ok(());
    }

    if report.groups.is_empty() {
        return Ok(());
    }
    // Deletion is destructive: list exactly what will go, then require
    // a typed confirmation. Anything other than yes/نعم cancels.
    println!();
    println!(
        "⚠️  سيُحذف {} ملفاً مكرراً وتُحرَّر {}، مع إبقاء أول نسخة من كل مجموعة.",
        report.total_redundant(),
        util::human_size(report.total_wasted())
    );
    println!(
        "   This will DELETE {} duplicate file(s), freeing {}, keeping the first copy of each group.",
        report.total_redundant(),
        util::human_size(report.total_wasted())
    );
    print!("اكتب yes أو نعم للتأكيد، أو أي شيء آخر للإلغاء / Type yes to confirm, anything else cancels: ");
    io::stdout().flush().ok();
    let mut answer = String::new();
    io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e| format!("تعذّرت قراءة الإدخال / Cannot read input: {}", e))?;
    let answer = answer.trim().to_lowercase();
    if answer != "yes" && answer != "y" && answer != "نعم" {
        println!("🚫 أُلغي الحذف، لم يُحذف أي ملف / Deletion cancelled — nothing was deleted.");
        return Ok(());
    }
    let (deleted, errors) = dedup::delete_keep_first(&report.groups);
    for path in &deleted {
        println!("🗑️  حُذف / Deleted: {}", path.display());
    }
    for error in &errors {
        eprintln!("⚠️  تعذّر حذف / Could not delete: {}", error);
    }
    println!(
        "✅ حُذف {} ملفاً، وحُرّرت {} / Deleted {} file(s), freed {}.",
        deleted.len(),
        util::human_size(report.total_wasted()),
        deleted.len(),
        util::human_size(report.total_wasted())
    );
    Ok(())
}

/// `search <folder> <query…>` — Arabic-aware filename search.
fn cmd_search(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &[], &[])?;
    if parsed.positional.len() < 2 {
        return Err(
            "ينقص المجلد أو كلمة البحث / Missing folder or query.\n   \
             الاستخدام / Usage: lecture-organizer search <folder> <query>"
                .to_string(),
        );
    }
    let folder = PathBuf::from(&parsed.positional[0]);
    let query = parsed.positional[1..].join(" ");
    let result = scan::scan_folder(&folder)?;
    let hits = search::search_files(&result.files, &query);
    println!(
        "🔎 البحث عن «{}» في {} / Searching for \"{}\" in {}",
        query,
        folder.display(),
        query,
        folder.display()
    );
    if hits.is_empty() {
        println!("😕 لا توجد نتائج مطابقة / No matching files found.");
        println!(
            "   تلميح: البحث يتجاهل التشكيل ويوحّد ة/ه وي/ى وأشكال الألف.\n   \
             Tip: search ignores Arabic diacritics and unifies ة/ه, ي/ى, and alef forms."
        );
        return Ok(());
    }
    println!(
        "✅ وُجدت {} نتيجة / Found {} result(s):\n",
        hits.len(),
        hits.len()
    );
    for hit in &hits {
        println!(
            "   {} {:<55} {:>12}",
            hit.file.category.icon(),
            util::truncate_chars(&hit.file.relative_display(), 55),
            hit.file.human_size()
        );
    }
    let total: u64 = hits.iter().map(|h| h.file.size).sum();
    println!(
        "\n💾 الحجم الكلي للنتائج / Total size of results: {}",
        util::human_size(total)
    );
    Ok(())
}

/// `report <folder> [--html file] [--md file]` — course index.
/// With no output flags, the Markdown report is printed to stdout.
fn cmd_report(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &["html", "md"], &[])?;
    let folder = require_folder(
        &parsed,
        "lecture-organizer report <folder> [--html file] [--md file]",
    )?;
    let result = scan::scan_folder(&folder)?;

    let mut wrote_any = false;
    if let Some(md_path) = parsed.value("md") {
        write_text_file(Path::new(md_path), &report::generate_markdown(&result))?;
        println!(
            "📝 كُتب تقرير Markdown / Markdown report written: {}",
            md_path
        );
        wrote_any = true;
    }
    if let Some(html_path) = parsed.value("html") {
        write_text_file(Path::new(html_path), &report::generate_html(&result))?;
        println!(
            "🌐 كُتب تقرير HTML / HTML report written: {}",
            html_path
        );
        wrote_any = true;
    }
    if !wrote_any {
        print!("{}", report::generate_markdown(&result));
    } else {
        println!(
            "📚 {} ملفاً، {} / {} file(s), {}",
            result.file_count(),
            util::human_size(result.total_size()),
            result.file_count(),
            util::human_size(result.total_size())
        );
    }
    Ok(())
}

/// Write a text file, creating parent folders as needed.
fn write_text_file(path: &Path, content: &str) -> Result<(), String> {
    util::ensure_parent_dir(path).map_err(|e| {
        format!(
            "تعذّر إنشاء مجلد الإخراج / Cannot create output folder for {}: {}",
            path.display(),
            e
        )
    })?;
    std::fs::write(path, content).map_err(|e| {
        format!(
            "تعذّرت كتابة الملف / Cannot write file {}: {}",
            path.display(),
            e
        )
    })
}

/// `rename <folder> --course NAME [--dry-run|--apply]` — bulk rename.
/// Dry-run is the default; `--apply` performs the rename.
fn cmd_rename(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &["course"], &["dry-run", "apply"])?;
    let folder = require_folder(
        &parsed,
        "lecture-organizer rename <folder> --course NAME [--dry-run|--apply]",
    )?;
    let course = parsed.value("course").ok_or_else(|| {
        "ينقص اسم المادة / Missing --course NAME.\n   \
         الاستخدام / Usage: lecture-organizer rename <folder> --course NAME [--dry-run|--apply]"
            .to_string()
    })?;
    if parsed.has("dry-run") && parsed.has("apply") {
        return Err(
            "لا يمكن الجمع بين --dry-run و --apply / --dry-run and --apply cannot be combined."
                .to_string(),
        );
    }
    let apply = parsed.has("apply");

    let result = scan::scan_folder(&folder)?;
    let plans = rename::plan_renames(&folder, &result.files, course)?;
    if plans.is_empty() {
        println!(
            "😕 لا توجد ملفات محاضرات مباشرة داخل المجلد / No lecture files directly inside the folder."
        );
        println!(
            "   تُعاد تسمية ملفات PDF/الفيديو/الصوت/الصور/المستندات في المجلد نفسه فقط، لا المجلدات الفرعية.\n   \
             Only PDF/video/audio/image/document files in the folder itself are renamed, not subfolders."
        );
        return Ok(());
    }

    let changing = plans.iter().filter(|p| !p.is_noop()).count();
    if apply {
        println!(
            "✏️  إعادة تسمية {} ملفاً في {} / Renaming {} file(s) in {}:",
            changing,
            folder.display(),
            changing,
            folder.display()
        );
    } else {
        println!(
            "👀 معاينة فقط (لن يتغيّر شيء) — {} ملفاً في {} / Dry-run preview (nothing will change) — {} file(s) in {}:",
            changing,
            folder.display(),
            changing,
            folder.display()
        );
    }
    for plan in &plans {
        if plan.is_noop() {
            println!("   ✅ {} (كما هو / already correct)", plan.old_name());
        } else {
            println!("   {}  ←  {}", plan.new_name(), plan.old_name());
        }
    }

    let collisions = rename::find_collisions(&plans);
    if !collisions.is_empty() {
        println!();
        for problem in &collisions {
            println!("⚠️  {}", problem);
        }
    }

    if !apply {
        println!();
        println!(
            "ℹ️  للتنفيذ الفعلي أضف --apply / To actually rename, add --apply:\n   \
             lecture-organizer rename {} --course {} --apply",
            folder.display(),
            course
        );
        return Ok(());
    }

    let outcome = rename::apply_renames(&plans);
    for plan in &outcome.renamed {
        println!("✅ {}  ←  {}", plan.new_name(), plan.old_name());
    }
    for error in &outcome.errors {
        eprintln!("❌ {}", error);
    }
    println!(
        "🎉 أُعيدت تسمية {} ملفاً ({} كما هو) / Renamed {} file(s), {} already correct.",
        outcome.renamed.len(),
        outcome.skipped_noop,
        outcome.renamed.len(),
        outcome.skipped_noop
    );
    if outcome.errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "حدثت {} مشكلة أثناء إعادة التسمية / {} problem(s) during rename",
            outcome.errors.len(),
            outcome.errors.len()
        ))
    }
}

/// `largest <folder> [N]` — the N biggest files (default 10).
fn cmd_largest(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &[], &[])?;
    let folder = require_folder(&parsed, "lecture-organizer largest <folder> [N]")?;
    let n: usize = match parsed.positional.get(1) {
        Some(text) => text.parse().map_err(|_| {
            format!(
                "العدد غير صالح: «{}» / Invalid count: '{}'",
                text, text
            )
        })?,
        None => 10,
    };
    if n == 0 {
        return Err("العدد يجب أن يكون أكبر من صفر / Count must be greater than zero.".to_string());
    }
    let result = scan::scan_folder(&folder)?;
    let top = result.largest(n);
    println!(
        "🐘 أكبر {} ملفات في {} / Largest {} file(s) in {}:",
        top.len(),
        folder.display(),
        top.len(),
        folder.display()
    );
    if top.is_empty() {
        println!("⚠️  المجلد فارغ / The folder is empty.");
        return Ok(());
    }
    for (index, file) in top.iter().enumerate() {
        println!(
            "{:>3}. {} {:<52} {:>12}  ({})",
            index + 1,
            file.category.icon(),
            util::truncate_chars(&file.relative_display(), 52),
            file.human_size(),
            util::percent(file.size, result.total_size())
        );
    }
    let top_total: u64 = top.iter().map(|f| f.size).sum();
    println!(
        "\n💾 مجموعها {} من {} ({}) / Together {} of {} ({}).",
        util::human_size(top_total),
        util::human_size(result.total_size()),
        util::percent(top_total, result.total_size()),
        util::human_size(top_total),
        util::human_size(result.total_size()),
        util::percent(top_total, result.total_size())
    );
    Ok(())
}

/// `manifest <folder> <file>` — write a backup manifest.
fn cmd_manifest(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &[], &[])?;
    if parsed.positional.len() < 2 {
        return Err(
            "ينقص المجلد أو ملف الجرد / Missing folder or manifest file.\n   \
             الاستخدام / Usage: lecture-organizer manifest <folder> <file>"
                .to_string(),
        );
    }
    let folder = PathBuf::from(&parsed.positional[0]);
    let out = PathBuf::from(&parsed.positional[1]);
    // A manifest written inside the folder it describes would list
    // itself with a stale checksum; warn clearly (but still allow it,
    // the next verify will flag it as changed/extra).
    if let (Ok(folder_abs), Ok(out_parent_abs)) = (
        folder.canonicalize(),
        out.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize(),
    ) {
        if out_parent_abs.starts_with(&folder_abs) {
            println!(
                "⚠️  تنبيه: ملف الجرد داخل المجلد نفسه، وسيظهر كملف متغيّر عند التحقق. الأفضل حفظه خارجه.\n   \
                 Warning: the manifest is inside the folder it describes and will show as changed on verify. Saving it outside is better."
            );
        }
    }
    let (written, errors) = manifest::write_manifest(&folder, &out)?;
    for error in &errors {
        eprintln!("⚠️  تعذّرت قراءة / Could not read: {}", error);
    }
    println!(
        "🧾 كُتب ملف الجرد: {} ({} ملفاً) / Manifest written: {} ({} file(s))",
        out.display(),
        written,
        out.display(),
        written
    );
    println!(
        "   للتحقق لاحقاً / To verify later: lecture-organizer verify {} {}",
        folder.display(),
        out.display()
    );
    Ok(())
}

/// `verify <folder> <file>` — check a folder against a manifest.
/// Exits non-zero when problems are found, so scripts can react.
fn cmd_verify(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args, &[], &[])?;
    if parsed.positional.len() < 2 {
        return Err(
            "ينقص المجلد أو ملف الجرد / Missing folder or manifest file.\n   \
             الاستخدام / Usage: lecture-organizer verify <folder> <file>"
                .to_string(),
        );
    }
    let folder = PathBuf::from(&parsed.positional[0]);
    let manifest_path = PathBuf::from(&parsed.positional[1]);
    println!(
        "🔍 التحقق من {} مقابل {} / Verifying {} against {}…",
        folder.display(),
        manifest_path.display(),
        folder.display(),
        manifest_path.display()
    );
    let report = manifest::verify_manifest(&folder, &manifest_path)?;
    manifest::print_verify_report(&report);
    if report.is_clean() {
        Ok(())
    } else {
        Err(format!(
            "المجلد لا يطابق ملف الجرد ({} مشكلة) / Folder does not match the manifest ({} problem(s))",
            report.problem_count(),
            report.problem_count()
        ))
    }
}

/// Bilingual help, Arabic first.
fn print_help() {
    println!(
        "\
📚 منظم المحاضرات / Lecture Organizer v{version}
أداة لتنظيم ملفات المحاضرات: فحص، تصنيف، بحث عربي، كشف تكرار، تقارير،
إعادة تسمية جماعية، وملفات جرد للنسخ الاحتياطي — دون أي مكتبات خارجية.
Organize lecture files: scan, classify, Arabic-aware search, duplicate
detection, reports, bulk rename, and backup manifests. Zero dependencies.

الاستخدام / Usage:
  lecture-organizer <command> [arguments]

الأوامر / Commands:
  scan <folder> [--files]
      فحص مجلد بشكل متكرر وعرض ملخص حسب النوع (عدد وحجم).
      Recursively scan a folder and summarize by type (count + size).
      --files يعرض كل ملف / also lists every file.

  duplicates <folder> [--delete-keep-first]
      كشف الملفات المكررة (نفس الحجم ونفس بصمة المحتوى) وعرض المساحة المهدرة.
      Find duplicate files (same size + same content hash), report wasted space.
      افتراضياً تقرير فقط؛ الحذف يحتاج العلم أعلاه وتأكيداً مكتوباً.
      Report-only by default; deletion needs the flag plus typed confirmation.

  search <folder> <query>
      بحث في أسماء الملفات مع تطبيع عربي: يتجاهل التشكيل والتطويل،
      ويوحّد ة/ه وي/ى وأشكال الألف (إ أ آ)، والأرقام العربية ١٢٣.
      Arabic-aware filename search: ignores diacritics/tatweel, unifies
      ة/ه, ي/ى, alef forms, and Arabic-Indic digits. Latin is case-insensitive.

  report <folder> [--html file] [--md file]
      إنشاء فهرس للمادة مجمّعاً حسب النوع والمجلد الفرعي، مع الأحجام والإجماليات.
      Generate a course index grouped by type and subfolder, with sizes/totals.
      بدون خيارات يُطبع تقرير Markdown / With no flags, Markdown goes to stdout.

  rename <folder> --course NAME [--dry-run|--apply]
      إعادة تسمية ملفات المحاضرات بنمط course-lecture-NN.ext بترتيب طبيعي.
      Bulk-rename lecture files to course-lecture-NN.ext in natural order.
      المعاينة هي الافتراضي؛ --apply للتنفيذ، ولا يُستبدل ملف موجود أبداً.
      Dry-run by default; --apply to execute. Existing files are never overwritten.

  largest <folder> [N]
      عرض أكبر N ملفات (الافتراضي 10) / Show the N largest files (default 10).

  manifest <folder> <file>
      كتابة ملف جرد للنسخة الاحتياطية: مسار نسبي وحجم وبصمة لكل ملف.
      Write a backup manifest: relative path, size, and checksum per file.

  verify <folder> <file>
      التحقق من مجلد مقابل ملف جرد: مفقود / متغيّر / زائد.
      Verify a folder against a manifest: missing / changed / extra.

  help | --help | -h        هذه المساعدة / This help.
  version | --version | -V  رقم الإصدار / Version number.

أمثلة / Examples:
  lecture-organizer scan ~/lectures/oracle
  lecture-organizer scan ~/lectures/oracle --files
  lecture-organizer duplicates ~/lectures/oracle
  lecture-organizer search ~/lectures/oracle المحاضرة الأولى
  lecture-organizer search ~/lectures/oracle sql join
  lecture-organizer report ~/lectures/oracle --html index.html --md index.md
  lecture-organizer rename ~/lectures/oracle --course oracle
  lecture-organizer rename ~/lectures/oracle --course oracle --apply
  lecture-organizer largest ~/lectures/oracle 20
  lecture-organizer manifest ~/lectures/oracle ~/backups/oracle.manifest
  lecture-organizer verify ~/lectures/oracle ~/backups/oracle.manifest",
        version = VERSION
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_positionals_switches_and_values() {
        let parsed = parse_args(
            &args(&["folder", "--course", "oracle", "--apply"]),
            &["course"],
            &["apply", "dry-run"],
        )
        .unwrap();
        assert_eq!(parsed.positional, vec!["folder"]);
        assert_eq!(parsed.value("course"), Some("oracle"));
        assert!(parsed.has("apply"));
        assert!(!parsed.has("dry-run"));
    }

    #[test]
    fn parse_inline_value_syntax() {
        let parsed = parse_args(&args(&["--course=قواعد-البيانات"]), &["course"], &[]).unwrap();
        assert_eq!(parsed.value("course"), Some("قواعد-البيانات"));
    }

    #[test]
    fn parse_rejects_unknown_and_missing_values() {
        assert!(parse_args(&args(&["--nope"]), &[], &[]).is_err());
        assert!(parse_args(&args(&["--course"]), &["course"], &[]).is_err());
        assert!(parse_args(&args(&["--apply=yes"]), &[], &["apply"]).is_err());
    }

    #[test]
    fn unknown_command_is_an_error() {
        assert!(run(&args(&["frobnicate"])).is_err());
    }

    #[test]
    fn help_and_version_succeed() {
        assert!(run(&args(&["help"])).is_ok());
        assert!(run(&args(&["--version"])).is_ok());
        assert!(run(&[]).is_ok());
    }
}
