//! Filename search with Arabic-aware normalization.
//!
//! Students name files inconsistently: `المحاضرة`, `المحاضره`,
//! `المُحَاضَرَة`, and `المحاضــرة` are all the same lecture. Search
//! normalizes both the query and every filename before comparing:
//!
//! - Arabic diacritics (tashkeel) are stripped.
//! - `ة` and `ه` are unified, as are `ي` and `ى`.
//! - `إ`, `أ`, `آ`, `ٱ` all become plain `ا`.
//! - Tatweel (`ـ`) is removed.
//! - Arabic-Indic digits (`١٢٣`) become Western digits (`123`).
//! - Latin text is lower-cased, so search is case-insensitive.
//!
//! بحث في أسماء الملفات مع تطبيع عربي: حذف التشكيل والتطويل،
//! وتوحيد ة/ه وي/ى وأشكال الألف، وتحويل الأرقام العربية.

use crate::scan::FileEntry;

/// Is this character an Arabic diacritic (tashkeel) that should be
/// stripped during normalization?
fn is_tashkeel(ch: char) -> bool {
    matches!(ch,
        '\u{064B}'..='\u{0652}'  // fathatan .. sukun
        | '\u{0653}'..='\u{0655}' // maddah, hamza above/below
        | '\u{0670}'              // superscript alef
        | '\u{06D6}'..='\u{06DC}' // Quranic annotation marks
        | '\u{06DF}'..='\u{06E4}'
        | '\u{06E7}' | '\u{06E8}'
        | '\u{06EA}'..='\u{06ED}'
    )
}

/// Map one character to its normalized form, or `None` if the
/// character should disappear entirely (diacritics, tatweel).
fn normalize_char(ch: char) -> Option<char> {
    if is_tashkeel(ch) {
        return None;
    }
    let mapped = match ch {
        // Tatweel / kashida.
        '\u{0640}' => return None,
        // Teh marbuta -> heh, alef maksura -> yeh.
        'ة' => 'ه',
        'ى' => 'ي',
        // All alef forms -> plain alef.
        'إ' | 'أ' | 'آ' | 'ٱ' | 'ٰ' => 'ا',
        // Hamza carriers fold to their base letters.
        'ؤ' => 'و',
        'ئ' => 'ي',
        // Arabic-Indic and Extended Arabic-Indic digits -> Western.
        '٠'..='٩' => char::from_digit(ch as u32 - '٠' as u32, 10).unwrap_or(ch),
        '۰'..='۹' => char::from_digit(ch as u32 - '۰' as u32, 10).unwrap_or(ch),
        // Underscores and dashes behave like spaces in file names, so
        // "lecture-01" is found by searching "lecture 01".
        '_' | '-' => ' ',
        _ => ch,
    };
    Some(mapped)
}

/// Normalize text for comparison: Arabic-aware folding (see module
/// docs), Latin lower-casing, and whitespace collapsing.
///
/// تطبيع النص للمقارنة: توحيد الحروف العربية، حذف التشكيل،
/// وأحرف لاتينية صغيرة.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_was_space = true; // also trims leading whitespace
    for ch in text.chars() {
        let Some(mapped) = normalize_char(ch) else {
            continue;
        };
        for lower in mapped.to_lowercase() {
            if lower.is_whitespace() {
                if !last_was_space {
                    out.push(' ');
                    last_was_space = true;
                }
            } else {
                out.push(lower);
                last_was_space = false;
            }
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Does `filename` match `query` after normalization? Every
/// whitespace-separated word of the query must appear in the
/// normalized filename, in any order — so `قواعد بيانات` finds
/// `محاضرة قواعد البيانات الأولى.pdf`.
///
/// هل يطابق اسم الملف كلمات البحث بعد التطبيع؟ كل كلمة يجب أن تظهر.
pub fn matches(filename: &str, query: &str) -> bool {
    let normalized_name = normalize(filename);
    let normalized_query = normalize(query);
    if normalized_query.is_empty() {
        return false;
    }
    normalized_query
        .split(' ')
        .all(|word| normalized_name.contains(word))
}

/// A search hit with a relevance score (higher is better).
#[derive(Debug, Clone)]
pub struct SearchHit<'a> {
    pub file: &'a FileEntry,
    pub score: i64,
}

/// Score how well a normalized filename matches a normalized query:
/// exact stem match beats prefix match beats plain substring, and
/// earlier occurrences rank above later ones.
fn score(normalized_name: &str, normalized_query: &str) -> i64 {
    let stem = normalized_name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(normalized_name);
    if stem == normalized_query {
        return 1000;
    }
    let mut total = 0i64;
    if stem.starts_with(normalized_query) {
        total += 500;
    }
    for word in normalized_query.split(' ') {
        if let Some(pos) = normalized_name.find(word) {
            // Earlier is better; cap the penalty so long paths do not
            // drown out the exact/prefix bonuses.
            total += 100 - (pos.min(90) as i64);
        }
    }
    total
}

/// Search scanned files by filename (the relative path is searched
/// too, so a query can include a subfolder name). Results are sorted
/// by relevance, then natural path order.
///
/// البحث في أسماء الملفات ومساراتها النسبية، مرتبة بالأهمية.
pub fn search_files<'a>(files: &'a [FileEntry], query: &str) -> Vec<SearchHit<'a>> {
    let normalized_query = normalize(query);
    if normalized_query.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<SearchHit<'a>> = files
        .iter()
        .filter_map(|file| {
            let haystack = normalize(&file.relative_display());
            if matches(&file.relative_display(), query) {
                Some(SearchHit {
                    file,
                    score: score(&haystack, &normalized_query),
                })
            } else {
                None
            }
        })
        .collect();
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| {
                crate::util::natural_cmp(
                    &a.file.relative_display(),
                    &b.file.relative_display(),
                )
            })
    });
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tashkeel() {
        assert_eq!(normalize("المُحَاضَرَةُ"), "المحاضره");
        assert_eq!(normalize("بِسْمِ اللَّهِ"), "بسم الله");
    }

    #[test]
    fn unifies_teh_marbuta_and_heh() {
        assert_eq!(normalize("محاضرة"), normalize("محاضره"));
        assert_eq!(normalize("مدرسة"), "مدرسه");
    }

    #[test]
    fn unifies_yeh_and_alef_maksura() {
        assert_eq!(normalize("على"), normalize("علي"));
        assert_eq!(normalize("مستشفى"), "مستشفي");
    }

    #[test]
    fn unifies_alef_forms() {
        assert_eq!(normalize("إسلام"), "اسلام");
        assert_eq!(normalize("أحمد"), "احمد");
        assert_eq!(normalize("آية"), "ايه");
        assert_eq!(normalize("ٱلسلام"), "السلام");
    }

    #[test]
    fn removes_tatweel() {
        assert_eq!(normalize("محاضـــرة"), "محاضره");
        assert_eq!(normalize("الســـلام"), "السلام");
    }

    #[test]
    fn arabic_indic_digits_become_western() {
        assert_eq!(normalize("محاضرة ١٢"), "محاضره 12");
        assert_eq!(normalize("درس ٣"), "درس 3");
    }

    #[test]
    fn latin_is_case_insensitive() {
        assert_eq!(normalize("Lecture SQL"), "lecture sql");
        assert!(matches("Oracle-Lecture-01.PDF", "oracle lecture"));
        assert!(matches("DATABASE notes.docx", "database"));
    }

    #[test]
    fn separators_behave_like_spaces() {
        assert!(matches("lecture_01-intro.pdf", "lecture 01 intro"));
    }

    #[test]
    fn every_query_word_must_match() {
        assert!(matches("محاضرة قواعد البيانات الأولى.pdf", "قواعد بيانات"));
        assert!(!matches("محاضرة قواعد البيانات الأولى.pdf", "شبكات"));
        assert!(!matches("anything.pdf", ""));
        assert!(!matches("anything.pdf", "   "));
    }

    #[test]
    fn student_spelling_variants_all_match() {
        // The same lecture named four different ways.
        for name in [
            "المحاضرة الأولى.pdf",
            "المحاضره الاولي.pdf",
            "المُحَاضَرَة الْأُولَى.pdf",
            "المحاضــرة الأولى.pdf",
        ] {
            assert!(matches(name, "المحاضرة الأولى"), "name={name}");
        }
    }
}
