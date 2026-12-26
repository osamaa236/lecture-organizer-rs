//! Small shared helpers: human-readable sizes, natural sorting,
//! HTML/Markdown escaping, and path display utilities.
//!
//! أدوات مساعدة مشتركة: أحجام مقروءة، ترتيب طبيعي، وهروب نصوص HTML/Markdown.

use std::cmp::Ordering;
use std::path::Path;

/// Format a byte count in a human-readable form, e.g. `1.50 MB`.
///
/// يعرض الحجم بصورة مقروءة للإنسان، مثل `1.50 MB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    let mut size = bytes as f64;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    // One decimal is enough for large values; two for small ones so that
    // e.g. 1536 bytes reads "1.50 KB" rather than "1.5 KB" inconsistently.
    if size >= 100.0 {
        format!("{:.1} {}", size, UNITS[unit])
    } else {
        format!("{:.2} {}", size, UNITS[unit])
    }
}

/// Format an integer with thousands separators, e.g. `12,345`.
///
/// تنسيق الأعداد بفواصل الآلاف.
pub fn format_number(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Percentage of `part` out of `total`, formatted with one decimal.
/// Returns `"0.0%"` when `total` is zero instead of dividing by zero.
pub fn percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "0.0%".to_string();
    }
    format!("{:.1}%", (part as f64 / total as f64) * 100.0)
}

/// Lower-cased file extension without the dot, if the path has one.
///
/// امتداد الملف بأحرف صغيرة وبدون النقطة.
pub fn extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty())
}

/// The file name component of a path as a lossy string.
pub fn file_name_str(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Display a relative path with forward slashes on every platform, so
/// manifests and reports look identical on Windows, macOS, and Linux.
pub fn relative_display(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Escape the five characters that are special in HTML text/attributes.
///
/// هروب الأحرف الخاصة في HTML حتى لا تكسر أسماء الملفات الصفحة.
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Escape characters that would break a Markdown table cell.
pub fn escape_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '|' => out.push_str("\\|"),
            '\\' => out.push_str("\\\\"),
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

/// Compare two strings "naturally": embedded runs of digits are compared
/// numerically, so `lecture-2` sorts before `lecture-10`. Latin letters
/// are compared case-insensitively; Arabic text compares by code point,
/// which gives a stable, deterministic order.
///
/// مقارنة طبيعية: الأرقام داخل الاسم تُقارن عددياً، فتأتي
/// `lecture-2` قبل `lecture-10`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < a_chars.len() && j < b_chars.len() {
        let ca = a_chars[i];
        let cb = b_chars[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            // Consume both digit runs and compare them as numbers:
            // first by significant length, then lexicographically.
            let start_a = i;
            while i < a_chars.len() && a_chars[i].is_ascii_digit() {
                i += 1;
            }
            let start_b = j;
            while j < b_chars.len() && b_chars[j].is_ascii_digit() {
                j += 1;
            }
            let num_a: String = a_chars[start_a..i].iter().collect();
            let num_b: String = b_chars[start_b..j].iter().collect();
            let sig_a = num_a.trim_start_matches('0');
            let sig_b = num_b.trim_start_matches('0');
            let ord = sig_a
                .len()
                .cmp(&sig_b.len())
                .then_with(|| sig_a.cmp(sig_b))
                // Same numeric value: fewer leading zeros first, so the
                // ordering stays total and deterministic ("2" < "02").
                .then_with(|| num_a.len().cmp(&num_b.len()));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let lower_a: Vec<char> = ca.to_lowercase().collect();
            let lower_b: Vec<char> = cb.to_lowercase().collect();
            let ord = lower_a.cmp(&lower_b);
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    // Whichever string still has characters left is the greater one.
    (a_chars.len() - i).cmp(&(b_chars.len() - j))
}

/// Sort a slice of strings in natural order (see [`natural_cmp`]).
pub fn natural_sort(items: &mut [String]) {
    items.sort_by(|a, b| natural_cmp(a, b));
}

/// Truncate a string to at most `max_chars` characters, adding `…`
/// when something was cut. Works on character boundaries, so Arabic
/// text is never split in the middle of a code point.
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Pad a string on the right with spaces to a display width, counting
/// characters (not bytes) so Arabic names align reasonably.
pub fn pad_right(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len >= width {
        text.to_string()
    } else {
        format!("{}{}", text, " ".repeat(width - len))
    }
}

/// Create the parent directory of `path` if it has one and it does not
/// exist yet. Used before writing reports and manifests.
pub fn ensure_parent_dir(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn human_size_bytes_and_kilobytes() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1), "1 B");
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.00 KB");
        assert_eq!(human_size(1536), "1.50 KB");
    }

    #[test]
    fn human_size_megabytes_and_beyond() {
        assert_eq!(human_size(1024 * 1024), "1.00 MB");
        assert_eq!(human_size(5 * 1024 * 1024 + 512 * 1024), "5.50 MB");
        assert_eq!(human_size(1024 * 1024 * 1024), "1.00 GB");
        assert_eq!(human_size(2 * 1024 * 1024 * 1024), "2.00 GB");
        assert_eq!(human_size(150 * 1024 * 1024), "150.0 MB");
    }

    #[test]
    fn format_number_adds_separators() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(42), "42");
        assert_eq!(format_number(1000), "1,000");
        assert_eq!(format_number(1234567), "1,234,567");
    }

    #[test]
    fn percent_handles_zero_total() {
        assert_eq!(percent(0, 0), "0.0%");
        assert_eq!(percent(1, 4), "25.0%");
        assert_eq!(percent(3, 3), "100.0%");
    }

    #[test]
    fn extension_is_lowercased() {
        assert_eq!(
            extension_lower(&PathBuf::from("Lecture.PDF")).as_deref(),
            Some("pdf")
        );
        assert_eq!(extension_lower(&PathBuf::from("noext")), None);
        assert_eq!(
            extension_lower(&PathBuf::from("archive.tar.GZ")).as_deref(),
            Some("gz")
        );
    }

    #[test]
    fn natural_order_puts_2_before_10() {
        let mut names = vec![
            "lecture-10.pdf".to_string(),
            "lecture-2.pdf".to_string(),
            "lecture-1.pdf".to_string(),
            "lecture-20.pdf".to_string(),
            "lecture-3.pdf".to_string(),
        ];
        natural_sort(&mut names);
        assert_eq!(
            names,
            vec![
                "lecture-1.pdf",
                "lecture-2.pdf",
                "lecture-3.pdf",
                "lecture-10.pdf",
                "lecture-20.pdf"
            ]
        );
    }

    #[test]
    fn natural_cmp_is_case_insensitive_and_total() {
        assert_eq!(natural_cmp("Alpha", "alpha"), Ordering::Equal);
        assert_eq!(natural_cmp("a2", "a02"), Ordering::Less);
        assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
        assert_eq!(natural_cmp("محاضرة 2", "محاضرة 10"), Ordering::Less);
        assert_eq!(natural_cmp("same", "same"), Ordering::Equal);
    }

    #[test]
    fn escape_html_neutralises_markup() {
        assert_eq!(
            escape_html("<script>\"x\" & 'y'</script>"),
            "&lt;script&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/script&gt;"
        );
        assert_eq!(escape_html("محاضرة عادية"), "محاضرة عادية");
    }

    #[test]
    fn escape_markdown_escapes_pipes() {
        assert_eq!(escape_markdown("a|b"), "a\\|b");
        assert_eq!(escape_markdown("a\nb"), "a b");
    }

    #[test]
    fn truncate_and_pad_are_char_safe() {
        assert_eq!(truncate_chars("محاضرة طويلة", 4), "محا…");
        assert_eq!(truncate_chars("قصير", 10), "قصير");
        assert_eq!(pad_right("ab", 5), "ab   ");
        assert_eq!(pad_right("abcdef", 3), "abcdef");
    }
}
