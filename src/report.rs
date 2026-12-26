//! Course-folder index reports in Markdown and HTML.
//!
//! Both formats group files by type, then by subfolder, and include
//! per-file sizes plus totals. The HTML report is a single
//! self-contained, right-to-left page (inline CSS, no external
//! assets) and every filename is HTML-escaped.
//!
//! تقارير فهرس لمجلد المادة بصيغتي Markdown وHTML، مجمّعة حسب
//! النوع ثم المجلد الفرعي، مع الأحجام والإجماليات.

use crate::classify::Category;
use crate::scan::{FileEntry, ScanResult};
use crate::util::{
    escape_html, escape_markdown, format_number, human_size, natural_cmp, percent,
};
use std::collections::BTreeMap;

/// Title used in reports: the folder's own name, falling back to the
/// full path for roots like `/`.
pub fn report_title(scan: &ScanResult) -> String {
    scan.root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| scan.root.display().to_string())
}

/// Group files by category, then by parent subfolder. Categories keep
/// their canonical order; subfolders and files are in natural order.
fn grouped(scan: &ScanResult) -> Vec<(Category, Vec<(String, Vec<&FileEntry>)>)> {
    let mut result = Vec::new();
    for category in Category::all() {
        let files = scan.files_in_category(category);
        if files.is_empty() {
            continue;
        }
        let mut by_folder: BTreeMap<String, Vec<&FileEntry>> = BTreeMap::new();
        for file in files {
            by_folder
                .entry(file.parent_display())
                .or_default()
                .push(file);
        }
        let mut folders: Vec<(String, Vec<&FileEntry>)> = by_folder.into_iter().collect();
        folders.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        result.push((category, folders));
    }
    result
}

/// Generate a Markdown index of the scanned folder.
///
/// توليد فهرس Markdown للمجلد.
pub fn generate_markdown(scan: &ScanResult) -> String {
    let title = report_title(scan);
    let total = scan.total_size();
    let mut out = String::new();
    out.push_str(&format!("# 📚 فهرس محاضرات: {}\n\n", escape_markdown(&title)));
    out.push_str(&format!(
        "- **المجلد / Folder:** `{}`\n",
        escape_markdown(&scan.root.display().to_string())
    ));
    out.push_str(&format!(
        "- **عدد الملفات / Files:** {}\n",
        format_number(scan.file_count() as u64)
    ));
    out.push_str(&format!(
        "- **عدد المجلدات / Folders:** {}\n",
        format_number(scan.dir_count as u64)
    ));
    out.push_str(&format!(
        "- **الحجم الكلي / Total size:** {} ({} بايت / bytes)\n",
        human_size(total),
        format_number(total)
    ));
    let subfolders: Vec<String> = scan
        .subfolders()
        .into_iter()
        .filter(|f| f != ".")
        .collect();
    if !subfolders.is_empty() {
        out.push_str(&format!(
            "- **المجلدات الفرعية / Subfolders:** {}\n",
            subfolders
                .iter()
                .map(|f| escape_markdown(f))
                .collect::<Vec<_>>()
                .join("، ")
        ));
    }
    out.push('\n');

    out.push_str("## 📊 الملخص حسب النوع / Summary by type\n\n");
    out.push_str("| النوع / Type | العدد / Count | الحجم / Size | النسبة / Share |\n");
    out.push_str("|---|---:|---:|---:|\n");
    let counts = scan.count_by_category();
    let sizes = scan.size_by_category();
    for category in Category::all() {
        if let Some(count) = counts.get(&category) {
            let size = sizes.get(&category).copied().unwrap_or(0);
            out.push_str(&format!(
                "| {} {} | {} | {} | {} |\n",
                category.icon(),
                category.label_bilingual(),
                count,
                human_size(size),
                percent(size, total)
            ));
        }
    }
    out.push_str(&format!(
        "| **المجموع / Total** | **{}** | **{}** | **100.0%** |\n\n",
        scan.file_count(),
        human_size(total)
    ));

    for (category, folders) in grouped(scan) {
        let cat_files = scan.files_in_category(category);
        let cat_size: u64 = cat_files.iter().map(|f| f.size).sum();
        out.push_str(&format!(
            "## {} {} ({} ملفاً / files، {})\n\n",
            category.icon(),
            category.label_bilingual(),
            cat_files.len(),
            human_size(cat_size)
        ));
        for (folder, files) in folders {
            let folder_size: u64 = files.iter().map(|f| f.size).sum();
            if folder == "." {
                out.push_str(&format!(
                    "### 📁 المجلد الرئيسي / Root ({})\n\n",
                    human_size(folder_size)
                ));
            } else {
                out.push_str(&format!(
                    "### 📁 {}/ ({})\n\n",
                    escape_markdown(&folder),
                    human_size(folder_size)
                ));
            }
            out.push_str("| الملف / File | الحجم / Size |\n|---|---:|\n");
            for file in files {
                out.push_str(&format!(
                    "| {} | {} |\n",
                    escape_markdown(&file.name()),
                    file.human_size()
                ));
            }
            out.push('\n');
        }
    }

    out.push_str("---\n\n");
    out.push_str("*أُنشئ بواسطة منظم المحاضرات / Generated by Lecture Organizer (lecture-organizer).*\n");
    out
}

/// Inline stylesheet for the HTML report. Kept deliberately simple and
/// readable on phones, since students often open the index there.
const HTML_CSS: &str = "\
body{font-family:'Segoe UI',Tahoma,Arial,sans-serif;background:#f7f5f0;color:#1f2937;\
margin:0;padding:24px;line-height:1.7}\
main{max-width:900px;margin:0 auto;background:#fff;border-radius:14px;\
padding:28px 32px;box-shadow:0 2px 14px rgba(0,0,0,.08)}\
h1{font-size:1.6rem;margin:0 0 8px;color:#14532d}\
h2{font-size:1.25rem;margin:28px 0 10px;color:#14532d;\
border-bottom:2px solid #d1fae5;padding-bottom:6px}\
h3{font-size:1.05rem;margin:18px 0 6px;color:#374151}\
table{border-collapse:collapse;width:100%;margin:8px 0 16px}\
th,td{border:1px solid #e5e7eb;padding:7px 10px;text-align:right}\
th{background:#ecfdf5}\
td.size,th.size{text-align:left;direction:ltr;white-space:nowrap}\
tr.total td{font-weight:bold;background:#f0fdf4}\
.meta{color:#4b5563}\
footer{margin-top:32px;color:#6b7280;font-size:.9rem;text-align:center}\
code{background:#f3f4f6;padding:1px 6px;border-radius:6px;direction:ltr;display:inline-block}";

/// Generate a self-contained RTL HTML index of the scanned folder.
/// Every filename and path is escaped, so a file named
/// `<script>.pdf` cannot break (or inject into) the page.
///
/// توليد فهرس HTML مستقل باتجاه RTL، مع هروب كل أسماء الملفات.
pub fn generate_html(scan: &ScanResult) -> String {
    let title = report_title(scan);
    let total = scan.total_size();
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"ar\" dir=\"rtl\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<title>فهرس محاضرات: {}</title>\n",
        escape_html(&title)
    ));
    out.push_str(&format!("<style>{}</style>\n</head>\n<body>\n<main>\n", HTML_CSS));
    out.push_str(&format!(
        "<h1>📚 فهرس محاضرات: {}</h1>\n",
        escape_html(&title)
    ));
    out.push_str(&format!(
        "<p class=\"meta\">المجلد / Folder: <code>{}</code><br>\n",
        escape_html(&scan.root.display().to_string())
    ));
    out.push_str(&format!(
        "عدد الملفات / Files: {} &nbsp;•&nbsp; المجلدات / Folders: {} &nbsp;•&nbsp; \
         الحجم الكلي / Total size: {} ({} بايت / bytes)</p>\n",
        format_number(scan.file_count() as u64),
        format_number(scan.dir_count as u64),
        human_size(total),
        format_number(total)
    ));

    out.push_str("<h2>📊 الملخص حسب النوع / Summary by type</h2>\n<table>\n");
    out.push_str(
        "<tr><th>النوع / Type</th><th>العدد / Count</th>\
         <th class=\"size\">الحجم / Size</th><th>النسبة / Share</th></tr>\n",
    );
    let counts = scan.count_by_category();
    let sizes = scan.size_by_category();
    for category in Category::all() {
        if let Some(count) = counts.get(&category) {
            let size = sizes.get(&category).copied().unwrap_or(0);
            out.push_str(&format!(
                "<tr class=\"{}\"><td>{} {}</td><td>{}</td>\
                 <td class=\"size\">{}</td><td>{}</td></tr>\n",
                category.slug(),
                category.icon(),
                escape_html(&category.label_bilingual()),
                count,
                human_size(size),
                percent(size, total)
            ));
        }
    }
    out.push_str(&format!(
        "<tr class=\"total\"><td>المجموع / Total</td><td>{}</td>\
         <td class=\"size\">{}</td><td>100.0%</td></tr>\n</table>\n",
        scan.file_count(),
        human_size(total)
    ));

    for (category, folders) in grouped(scan) {
        let cat_files = scan.files_in_category(category);
        let cat_size: u64 = cat_files.iter().map(|f| f.size).sum();
        out.push_str(&format!(
            "<h2 id=\"{}\">{} {} ({} ملفاً / files، {})</h2>\n",
            category.slug(),
            category.icon(),
            escape_html(&category.label_bilingual()),
            cat_files.len(),
            human_size(cat_size)
        ));
        for (folder, files) in folders {
            let folder_size: u64 = files.iter().map(|f| f.size).sum();
            if folder == "." {
                out.push_str(&format!(
                    "<h3>📁 المجلد الرئيسي / Root ({})</h3>\n",
                    human_size(folder_size)
                ));
            } else {
                out.push_str(&format!(
                    "<h3>📁 {}/ ({})</h3>\n",
                    escape_html(&folder),
                    human_size(folder_size)
                ));
            }
            out.push_str(
                "<table>\n<tr><th>الملف / File</th>\
                 <th class=\"size\">الحجم / Size</th></tr>\n",
            );
            for file in files {
                out.push_str(&format!(
                    "<tr><td>{}</td><td class=\"size\">{}</td></tr>\n",
                    escape_html(&file.name()),
                    file.human_size()
                ));
            }
            out.push_str("</table>\n");
        }
    }

    out.push_str(
        "<footer>أُنشئ بواسطة منظم المحاضرات / \
         Generated by Lecture Organizer (lecture-organizer).</footer>\n",
    );
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scan_folder;
    use std::fs;
    use std::path::PathBuf;

    fn sample_scan(tag: &str) -> (PathBuf, ScanResult) {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-report-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("week1")).unwrap();
        fs::write(dir.join("intro.pdf"), vec![1u8; 2048]).unwrap();
        fs::write(dir.join("week1/lecture-1.mp4"), vec![2u8; 4096]).unwrap();
        fs::write(dir.join("week1/notes.txt"), b"hello").unwrap();
        let scan = scan_folder(&dir).unwrap();
        (dir, scan)
    }

    #[test]
    fn markdown_report_has_summary_and_files() {
        let (dir, scan) = sample_scan("md");
        let md = generate_markdown(&scan);
        assert!(md.contains("فهرس محاضرات"));
        assert!(md.contains("intro.pdf"));
        assert!(md.contains("lecture-1.mp4"));
        assert!(md.contains("week1/"));
        assert!(md.contains("المجموع / Total"));
        assert!(md.contains("2.00 KB")); // intro.pdf
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn html_report_is_rtl_and_complete() {
        let (dir, scan) = sample_scan("html");
        let html = generate_html(&scan);
        assert!(html.contains("dir=\"rtl\""));
        assert!(html.contains("lang=\"ar\""));
        assert!(html.contains("intro.pdf"));
        assert!(html.contains("</html>"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn html_report_escapes_dangerous_filenames() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-report-escape-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // Angle brackets are legal in Unix filenames.
        let nasty = dir.join("<script>alert(1)</script>.pdf");
        if fs::write(&nasty, b"x").is_ok() {
            let scan = scan_folder(&dir).unwrap();
            let html = generate_html(&scan);
            assert!(!html.contains("<script>alert(1)</script>.pdf"));
            assert!(html.contains("&lt;script&gt;"));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_folder_still_reports() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-report-empty-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let scan = scan_folder(&dir).unwrap();
        assert!(generate_markdown(&scan).contains("0 B"));
        assert!(generate_html(&scan).contains("0 B"));
        let _ = fs::remove_dir_all(&dir);
    }
}
