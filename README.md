# 📚 منظم المحاضرات — Lecture Organizer

أداة سطر أوامر مكتوبة بلغة **Rust** لتنظيم ملفات المحاضرات، **دون أي مكتبات خارجية** (المكتبة القياسية فقط). صُممت لأستاذ يجمع محاضراته من مصادر كثيرة: ملفات PDF وفيديوهات وتسجيلات صوتية وصور سبورة ومستندات، بأسماء عربية وإنجليزية مختلطة.

A **zero-dependency Rust** command-line tool (standard library only) for organizing lecture files: PDFs, videos, audio recordings, board photos, and documents with mixed Arabic/English filenames.

كل رسائل الأداة ثنائية اللغة، العربية أولاً ثم الإنجليزية. / Every message is bilingual, Arabic first, English second.

## ✨ المزايا / Features

- **فحص وتصنيف / Scan & classify** — فحص متكرر لأي مجلد مع ملخص حسب النوع (PDF، فيديو، صوت، صور، مستندات، كود، أرشيف، أخرى): العدد والحجم والنسبة. Recursive scan with a per-type summary (count, size, share).
- **كشف التكرار / Duplicate detection** — تجميع بالحجم أولاً ثم بصمة محتوى FNV-1a مكتوبة من الصفر مع قراءة متدفقة، وعرض المساحة المهدرة. الحذف اختياري ويتطلب تأكيداً مكتوباً. Size-grouping, then a hand-written streaming FNV-1a content hash; deletion is opt-in with typed confirmation.
- **بحث عربي ذكي / Arabic-aware search** — يتجاهل التشكيل والتطويل، ويوحّد `ة/ه` و`ي/ى` وأشكال الألف (`إ أ آ ٱ`)، ويحوّل الأرقام العربية (`١٢٣`)، وغير حساس لحالة الأحرف اللاتينية. Ignores diacritics/tatweel, unifies ة/ه, ي/ى, alef forms, and Arabic-Indic digits; Latin is case-insensitive.
- **تقارير فهرس / Index reports** — فهرس Markdown و/أو HTML (صفحة RTL مستقلة) مجمّع حسب النوع ثم المجلد الفرعي، مع الأحجام والإجماليات وهروب آمن لأسماء الملفات. Markdown and/or self-contained RTL HTML index, grouped by type and subfolder, with escaped filenames.
- **إعادة تسمية جماعية آمنة / Safe bulk rename** — نمط `course-lecture-NN.ext` بترتيب طبيعي (`2` قبل `10`)، معاينة افتراضياً، ولا يُستبدل ملف موجود أبداً (تنفيذ على مرحلتين). `course-lecture-NN.ext` in natural order, dry-run by default, never overwrites (two-phase rename).
- **أكبر الملفات / Largest files** — أكبر N ملفات مع نسبتها من الحجم الكلي. Top N files with share of total.
- **جرد النسخ الاحتياطي / Backup manifest & verify** — ملف نصي فيه المسار النسبي والحجم والبصمة لكل ملف، والتحقق منه لاحقاً: مفقود / متغيّر / زائد. Plain-text manifest (relative path, size, checksum) and verification: missing / changed / extra.

## 🔨 البناء / Build

يتطلب Rust (إصدار 2021). / Requires Rust (edition 2021).

```bash
git clone https://github.com/osamaonour/lecture-organizer-rs.git
cd lecture-organizer-rs
cargo build --release
# الملف التنفيذي / The binary:
./target/release/lecture-organizer help
```

تشغيل الاختبارات / Run the tests:

```bash
cargo test
```

## 🚀 الاستخدام / Usage

### فحص مجلد / Scan a folder

```bash
lecture-organizer scan ~/lectures/oracle
lecture-organizer scan ~/lectures/oracle --files   # مع قائمة كل الملفات / list every file too
```

```text
📂 المجلد / Folder: /home/osama/lectures/oracle
📄 الملفات / Files: 42   🗂️ المجلدات / Folders: 5   💾 الحجم الكلي / Total size: 1.24 GB
النوع / Type                    العدد      الحجم / Size     النسبة
------------------------------------------------------------------
📕 ملفات PDF / PDF                   18        96.40 MB       7.6%
🎬 فيديو / Video                     15         1.10 GB      88.7%
...
```

### كشف الملفات المكررة / Find duplicates

```bash
# تقرير فقط — لا يُحذف شيء / Report only, deletes nothing
lecture-organizer duplicates ~/lectures/oracle

# حذف النسخ الزائدة مع إبقاء الأولى (يطلب تأكيداً مكتوباً)
# Delete extras, keep the first copy (asks for typed confirmation)
lecture-organizer duplicates ~/lectures/oracle --delete-keep-first
```

### بحث عربي / Arabic-aware search

```bash
# يجد: المحاضرة الأولى.pdf / المحاضره الاولي.pdf / المُحَاضَرَة الْأُولَى.pdf
lecture-organizer search ~/lectures/oracle المحاضرة الأولى

lecture-organizer search ~/lectures/oracle sql join
lecture-organizer search ~/lectures/oracle محاضرة ١٢
```

### تقرير فهرس / Index report

```bash
# Markdown على الشاشة / Markdown to stdout
lecture-organizer report ~/lectures/oracle

# حفظ HTML وMarkdown / Save HTML and Markdown files
lecture-organizer report ~/lectures/oracle --html index.html --md index.md
```

### إعادة تسمية جماعية / Bulk rename

```bash
# معاينة فقط (الافتراضي) / Dry-run preview (default)
lecture-organizer rename ~/lectures/oracle --course oracle
#   oracle-lecture-01.pdf  ←  intro to sql.pdf
#   oracle-lecture-02.pdf  ←  lecture 2 select.pdf
#   oracle-lecture-03.pdf  ←  lecture 10 joins.pdf

# التنفيذ الفعلي / Actually rename
lecture-organizer rename ~/lectures/oracle --course oracle --apply

# اسم مادة عربي يعمل أيضاً / Arabic course names work too
lecture-organizer rename ~/lectures/databases --course "قواعد البيانات" --apply
```

تُعاد تسمية ملفات المحاضرات (PDF/فيديو/صوت/صور/مستندات) الموجودة مباشرة داخل المجلد فقط؛ المجلدات الفرعية وملفات الكود والأرشيف تبقى كما هي. ولا يُستبدل أي ملف موجود — عند وجود تعارض يتوقف التنفيذ ويُبلَّغ عنه.

Only lecture material (PDF/video/audio/image/document) directly inside the folder is renamed; subfolders, code, and archives keep their names. Existing files are never overwritten — a collision stops the run and is reported.

### أكبر الملفات / Largest files

```bash
lecture-organizer largest ~/lectures/oracle       # أكبر 10 / top 10
lecture-organizer largest ~/lectures/oracle 20    # أكبر 20 / top 20
```

### جرد النسخة الاحتياطية والتحقق / Backup manifest & verify

```bash
# إنشاء الجرد (احفظه خارج مجلد المحاضرات) / Create the manifest (keep it outside the folder)
lecture-organizer manifest ~/lectures/oracle ~/backups/oracle.manifest

# التحقق لاحقاً: مفقود / متغيّر / زائد — كود خروج غير صفري عند وجود مشاكل
# Verify later: missing / changed / extra — non-zero exit code on problems
lecture-organizer verify ~/lectures/oracle ~/backups/oracle.manifest
```

صيغة ملف الجرد نصية بسيطة، سطر لكل ملف: `بصمة ⇥ حجم ⇥ مسار-نسبي`. / The manifest is plain text, one line per file: `checksum ⇥ size ⇥ relative-path`.

### المساعدة والإصدار / Help & version

```bash
lecture-organizer help
lecture-organizer --version
```

## 🗂️ بنية المشروع / Project structure

```text
src/
├── main.rs       # واجهة سطر الأوامر والمساعدة ثنائية اللغة / CLI + bilingual help
├── scan.rs       # فحص متكرر وإحصائيات / recursive scan + statistics
├── classify.rs   # تصنيف حسب الامتداد / extension classification
├── dedup.rs      # كشف التكرار / duplicate detection
├── search.rs     # بحث مع تطبيع عربي / Arabic-aware search
├── report.rs     # تقارير Markdown وHTML / Markdown + HTML reports
├── rename.rs     # إعادة تسمية آمنة / safe bulk rename
├── manifest.rs   # جرد النسخ الاحتياطي والتحقق / manifest + verify
├── hash.rs       # بصمة FNV-1a من الصفر / hand-written FNV-1a hash
└── util.rs       # أحجام مقروءة، ترتيب طبيعي، هروب نصوص / helpers
```

## 📝 ملاحظات / Notes

- **صفر مكتبات خارجية** — كل شيء من المكتبة القياسية، بما فيه بصمة FNV-1a والترتيب الطبيعي والتطبيع العربي. Zero external crates — FNV-1a hashing, natural sort, and Arabic normalization are all hand-written.
- الروابط الرمزية لا تُتَّبع أثناء الفحص حتى لا تحدث حلقات أو عدّ مزدوج. Symbolic links are not followed during scans (no cycles, no double-counting).
- الملفات الفارغة تُتجاهل في كشف التكرار. Empty files are ignored by duplicate detection.
- بصمة FNV-1a مناسبة لكشف التكرار وتغيّر الملفات، وليست بصمة تشفيرية للأمان. FNV-1a suits duplicate/change detection; it is not a cryptographic hash.

## 📄 الترخيص / License

MIT © 2026 Osama Onour — انظر [LICENSE](LICENSE).
