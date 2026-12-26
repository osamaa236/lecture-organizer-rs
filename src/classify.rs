//! File classification by extension.
//!
//! Every file falls into exactly one [`Category`]: PDF, video, audio,
//! image, document, code, archive, or other. The extension lists are
//! deliberately generous — lecture folders accumulate all sorts of
//! formats over a semester.
//!
//! تصنيف الملفات حسب الامتداد: PDF، فيديو، صوت، صورة، مستند،
//! كود، أرشيف، أو أخرى.

use crate::util::extension_lower;
use std::path::Path;

/// The category a lecture file belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Pdf,
    Video,
    Audio,
    Image,
    Doc,
    Code,
    Archive,
    Other,
}

impl Category {
    /// All categories, in the order they are shown in summaries.
    pub fn all() -> [Category; 8] {
        [
            Category::Pdf,
            Category::Video,
            Category::Audio,
            Category::Image,
            Category::Doc,
            Category::Code,
            Category::Archive,
            Category::Other,
        ]
    }

    /// Arabic label (primary language of the CLI).
    pub fn label_ar(&self) -> &'static str {
        match self {
            Category::Pdf => "ملفات PDF",
            Category::Video => "فيديو",
            Category::Audio => "صوت",
            Category::Image => "صور",
            Category::Doc => "مستندات",
            Category::Code => "كود",
            Category::Archive => "أرشيف مضغوط",
            Category::Other => "أخرى",
        }
    }

    /// English label.
    pub fn label_en(&self) -> &'static str {
        match self {
            Category::Pdf => "PDF",
            Category::Video => "Video",
            Category::Audio => "Audio",
            Category::Image => "Images",
            Category::Doc => "Documents",
            Category::Code => "Code",
            Category::Archive => "Archives",
            Category::Other => "Other",
        }
    }

    /// Bilingual label, Arabic first: `فيديو / Video`.
    pub fn label_bilingual(&self) -> String {
        format!("{} / {}", self.label_ar(), self.label_en())
    }

    /// A small icon used in terminal summaries and reports.
    pub fn icon(&self) -> &'static str {
        match self {
            Category::Pdf => "📕",
            Category::Video => "🎬",
            Category::Audio => "🎧",
            Category::Image => "🖼️",
            Category::Doc => "📄",
            Category::Code => "💻",
            Category::Archive => "🗜️",
            Category::Other => "📦",
        }
    }

    /// Stable machine-readable slug, used as an HTML anchor / CSS class.
    pub fn slug(&self) -> &'static str {
        match self {
            Category::Pdf => "pdf",
            Category::Video => "video",
            Category::Audio => "audio",
            Category::Image => "image",
            Category::Doc => "doc",
            Category::Code => "code",
            Category::Archive => "archive",
            Category::Other => "other",
        }
    }

    /// Is this the kind of file that counts as lecture material for the
    /// bulk-rename command? Code samples and archives keep their names,
    /// because renaming them would break references between files.
    pub fn is_lecture_material(&self) -> bool {
        matches!(
            self,
            Category::Pdf | Category::Video | Category::Audio | Category::Image | Category::Doc
        )
    }
}

/// Extensions classified as PDF.
pub const PDF_EXTENSIONS: &[&str] = &["pdf"];

/// Extensions classified as video.
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpg", "mpeg", "3gp", "3g2", "ts",
    "mts", "m2ts", "vob", "ogv", "rm", "rmvb", "asf", "f4v", "divx", "swf",
];

/// Extensions classified as audio.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "wav", "ogg", "oga", "flac", "aac", "m4a", "wma", "opus", "aiff", "aif", "amr", "mid",
    "midi", "ra", "ape", "alac", "caf", "mka",
];

/// Extensions classified as images.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "tiff", "tif", "ico", "heic", "heif",
    "avif", "raw", "cr2", "nef", "psd", "ai", "eps", "xcf", "ppm", "pgm",
];

/// Extensions classified as documents (text, office, slides, e-books).
pub const DOC_EXTENSIONS: &[&str] = &[
    "doc", "docx", "odt", "rtf", "txt", "md", "markdown", "tex", "ppt", "pptx", "odp", "key",
    "xls", "xlsx", "ods", "csv", "tsv", "epub", "mobi", "azw", "azw3", "chm", "djvu", "xps",
    "pages", "numbers", "wpd", "log",
];

/// Extensions classified as source code / data / config.
pub const CODE_EXTENSIONS: &[&str] = &[
    "rs", "py", "pyw", "js", "mjs", "ts", "tsx", "jsx", "html", "htm", "css", "scss", "sass",
    "less", "c", "h", "cpp", "cxx", "cc", "hpp", "cs", "java", "class", "jar", "kt", "kts",
    "swift", "go", "rb", "php", "pl", "pm", "sh", "bash", "zsh", "bat", "cmd", "ps1", "sql",
    "r", "m", "lua", "hs", "ml", "clj", "ex", "exs", "erl", "dart", "vue", "svelte", "json",
    "jsonc", "xml", "yaml", "yml", "toml", "ini", "cfg", "conf", "env", "ipynb", "asm", "s",
    "vb", "vbs", "pas", "f90", "scala", "groovy", "gradle", "cmake", "mk", "dockerfile",
];

/// Extensions classified as archives / disk images / installers.
pub const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "lz4", "cab", "iso", "img",
    "dmg", "deb", "rpm", "msi", "apk", "ace", "arj", "lzh", "sit", "z",
];

/// Classify a single extension (with or without a leading dot,
/// any letter case). Unknown or empty extensions are [`Category::Other`].
///
/// تصنيف امتداد واحد، مع أو بدون نقطة، وبأي حالة أحرف.
pub fn classify_extension(extension: &str) -> Category {
    let ext = extension
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if ext.is_empty() {
        return Category::Other;
    }
    let ext = ext.as_str();
    if PDF_EXTENSIONS.contains(&ext) {
        Category::Pdf
    } else if VIDEO_EXTENSIONS.contains(&ext) {
        Category::Video
    } else if AUDIO_EXTENSIONS.contains(&ext) {
        Category::Audio
    } else if IMAGE_EXTENSIONS.contains(&ext) {
        Category::Image
    } else if DOC_EXTENSIONS.contains(&ext) {
        Category::Doc
    } else if CODE_EXTENSIONS.contains(&ext) {
        Category::Code
    } else if ARCHIVE_EXTENSIONS.contains(&ext) {
        Category::Archive
    } else {
        Category::Other
    }
}

/// Classify a file by its path's extension.
///
/// تصنيف ملف من مساره.
pub fn classify_path(path: &Path) -> Category {
    match extension_lower(path) {
        Some(ext) => classify_extension(&ext),
        None => Category::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn pdf_is_its_own_category() {
        assert_eq!(classify_extension("pdf"), Category::Pdf);
        assert_eq!(classify_extension(".PDF"), Category::Pdf);
        assert_eq!(classify_path(&PathBuf::from("محاضرة ١.pdf")), Category::Pdf);
    }

    #[test]
    fn video_extensions() {
        for ext in ["mp4", "mkv", "avi", "mov", "webm", "WMV", "3gp"] {
            assert_eq!(classify_extension(ext), Category::Video, "ext={ext}");
        }
    }

    #[test]
    fn audio_extensions() {
        for ext in ["mp3", "wav", "ogg", "flac", "m4a", "opus", "amr"] {
            assert_eq!(classify_extension(ext), Category::Audio, "ext={ext}");
        }
    }

    #[test]
    fn image_extensions() {
        for ext in ["jpg", "jpeg", "png", "gif", "webp", "svg", "heic"] {
            assert_eq!(classify_extension(ext), Category::Image, "ext={ext}");
        }
    }

    #[test]
    fn document_extensions() {
        for ext in ["docx", "pptx", "xlsx", "txt", "md", "epub", "odt"] {
            assert_eq!(classify_extension(ext), Category::Doc, "ext={ext}");
        }
    }

    #[test]
    fn code_extensions() {
        for ext in ["rs", "py", "sql", "java", "js", "html", "json", "ipynb"] {
            assert_eq!(classify_extension(ext), Category::Code, "ext={ext}");
        }
    }

    #[test]
    fn archive_extensions() {
        for ext in ["zip", "rar", "7z", "tar", "gz", "iso"] {
            assert_eq!(classify_extension(ext), Category::Archive, "ext={ext}");
        }
    }

    #[test]
    fn unknown_and_missing_extensions_are_other() {
        assert_eq!(classify_extension("xyz123"), Category::Other);
        assert_eq!(classify_extension(""), Category::Other);
        assert_eq!(classify_extension("."), Category::Other);
        assert_eq!(classify_path(&PathBuf::from("README")), Category::Other);
        assert_eq!(classify_path(&PathBuf::from(".gitignore")), Category::Other);
    }

    #[test]
    fn only_last_extension_counts() {
        // A zipped PDF is an archive, a backup of a video is "other".
        assert_eq!(classify_path(&PathBuf::from("slides.pdf.zip")), Category::Archive);
        assert_eq!(classify_path(&PathBuf::from("lecture.mp4.bak")), Category::Other);
    }

    #[test]
    fn labels_and_lecture_material_flag() {
        assert_eq!(Category::Video.label_en(), "Video");
        assert!(!Category::Video.label_ar().is_empty());
        assert!(Category::Pdf.is_lecture_material());
        assert!(Category::Video.is_lecture_material());
        assert!(!Category::Code.is_lecture_material());
        assert!(!Category::Archive.is_lecture_material());
        assert_eq!(Category::all().len(), 8);
    }
}
