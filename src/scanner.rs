use crate::crypto::sha256_hex;
use crate::db::Db;
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use walkdir::WalkDir;

const MAX_TEXT_READ: u64 = 2 * 1024 * 1024;
const MAX_CONTENT_CHARS: usize = 200_000;
const MAX_FILES_PER_SCAN: usize = 25_000;

#[derive(Serialize)]
pub struct ScanResult {
    pub indexed: usize,
    pub skipped: usize,
    pub errors: usize,
    pub truncated: bool,
}

pub fn classify(ext: &str) -> &'static str {
    match ext {
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "markdown" | "tex" | "epub"
        | "pages" | "xls" | "xlsx" | "ppt" | "pptx" | "csv" => "DOCUMENT",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "tif" | "tiff"
        | "heic" | "avif" | "psd" => "IMAGE",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" => "VIDEO",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "opus" | "mid" => "AUDIO",
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "mjs" | "cjs" | "json" | "yaml" | "yml"
        | "toml" | "xml" | "html" | "htm" | "css" | "scss" | "less" | "c" | "h" | "cpp"
        | "hpp" | "cs" | "java" | "kt" | "go" | "rb" | "php" | "swift" | "sh" | "bash"
        | "ps1" | "bat" | "sql" | "vue" | "svelte" | "lua" | "r" | "dart" | "ipynb" => "CODE",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "cab" | "lz4" | "zst" => "ARCHIVE",
        _ => "OTHER",
    }
}

pub fn is_text_extension(ext: &str) -> bool {
    matches!(
        ext,
        "txt" | "md" | "markdown" | "csv" | "tsv" | "log" | "json" | "yaml" | "yml" | "toml"
            | "xml" | "html" | "htm" | "css" | "scss" | "less" | "js" | "jsx" | "ts" | "tsx"
            | "mjs" | "cjs" | "rs" | "py" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "kt"
            | "go" | "rb" | "php" | "swift" | "sh" | "bash" | "ps1" | "bat" | "sql" | "vue"
            | "svelte" | "lua" | "r" | "dart" | "tex" | "ini" | "cfg" | "conf" | "env"
            | "rst" | "adoc" | "org" | "ipynb" | "srt" | "vtt"
    )
}

fn strip_xml_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(value: &mut String, max_chars: usize) {
    if let Some((idx, _)) = value.char_indices().nth(max_chars) {
        value.truncate(idx);
    }
}

fn extract_office(path: &Path, ext: &str) -> String {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return String::new(),
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(a) => a,
        Err(_) => return String::new(),
    };
    let mut parts: Vec<String> = Vec::new();
    let mut total_chars = 0usize;
    const MAX_PART_BYTES: u64 = 10 * 1024 * 1024;
    for i in 0..archive.len() {
        let entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let name = entry.name().to_string();
        let wanted = match ext {
            "docx" => name == "word/document.xml",
            "pptx" => name.starts_with("ppt/slides/slide") && name.ends_with(".xml"),
            "xlsx" => name == "xl/sharedStrings.xml" || name.starts_with("xl/worksheets/sheet"),
            "odt" | "ods" | "odp" => name == "content.xml",
            _ => false,
        };
        if !wanted || entry.size() > MAX_PART_BYTES {
            continue;
        }
        let mut bytes = Vec::new();
        if entry.take(MAX_PART_BYTES + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_PART_BYTES {
            continue;
        }
        let xml = String::from_utf8_lossy(&bytes);
        let text = strip_xml_tags(&xml);
        total_chars += text.chars().count();
        parts.push(text);
        if total_chars > MAX_CONTENT_CHARS {
            break;
        }
    }
    let mut joined = parts.join(" ");
    truncate_chars(&mut joined, MAX_CONTENT_CHARS);
    joined
}

fn extract_pdf_strings(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() && out.len() < MAX_CONTENT_CHARS {
        if bytes[i] == b'(' {
            let mut j = i + 1;
            let mut buf = Vec::new();
            let mut depth = 1;
            while j < bytes.len() && buf.len() < 4096 {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            buf.push(match bytes[j] {
                                b'n' => b'\n',
                                b'r' => b'\r',
                                b't' => b'\t',
                                other => other,
                            });
                            j += 1;
                        }
                    }
                    b'(' => {
                        depth += 1;
                        buf.push(b'(');
                        j += 1;
                    }
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            j += 1;
                            break;
                        }
                        buf.push(b')');
                        j += 1;
                    }
                    b if b >= 32 || b == b'\n' || b == b'\t' => {
                        buf.push(b);
                        j += 1;
                    }
                    _ => j += 1,
                }
            }
            if buf.len() >= 2 {
                let s = String::from_utf8_lossy(&buf);
                if s.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
                    out.push_str(&s);
                    out.push(' ');
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

fn extract_content(path: &Path, ext: &str) -> String {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if ext == "pdf" {
        if size > 20 * 1024 * 1024 {
            return String::new();
        }
        return std::fs::read(path)
            .map(|bytes| {
                let mut text = extract_pdf_strings(&bytes);
                truncate_chars(&mut text, MAX_CONTENT_CHARS);
                text
            })
            .unwrap_or_default();
    }
    if matches!(ext, "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp") {
        return extract_office(path, ext);
    }
    if !is_text_extension(ext) || size > MAX_TEXT_READ {
        return String::new();
    }
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return String::new(),
    };
    let mut buf = vec![0u8; MAX_TEXT_READ as usize];
    let n = file.read(&mut buf).unwrap_or(0);
    buf.truncate(n);
    let mut text = String::from_utf8_lossy(&buf).replace('\0', " ");
    truncate_chars(&mut text, MAX_CONTENT_CHARS);
    text
}

pub fn scan_folder(db: &Db, folder_id: i64, root: &Path, user_id: i64) -> Result<ScanResult, String> {
    let root_canon = root
        .canonicalize()
        .map_err(|e| format!("Folder cannot be read: {e}"))?;
    db.clear_folder_files(folder_id)?;
    let mut result = ScanResult { indexed: 0, skipped: 0, errors: 0, truncated: false };
    for entry in WalkDir::new(&root_canon)
        .follow_links(false)
        .max_depth(14)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            if e.file_type().is_dir() {
                !matches!(
                    name.as_ref(),
                    ".git" | "node_modules" | "target" | "$RECYCLE.BIN" | "System Volume Information"
                ) && !name.starts_with('.')
            } else {
                true
            }
        })
    {
        if result.indexed >= MAX_FILES_PER_SCAN {
            result.truncated = true;
            break;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                result.errors += 1;
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let canon = match path.canonicalize() {
            Ok(c) if c.starts_with(&root_canon) => c,
            _ => {
                result.skipped += 1;
                continue;
            }
        };
        let metadata = match std::fs::metadata(&canon) {
            Ok(m) => m,
            Err(_) => {
                result.errors += 1;
                continue;
            }
        };
        let filename = canon.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if filename.is_empty() {
            result.skipped += 1;
            continue;
        }
        let ext = canon
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let category = classify(&ext);
        let content = extract_content(&canon, &ext);
        let sha = if metadata.len() <= 5 * 1024 * 1024 {
            std::fs::read(&canon).map(|b| sha256_hex(&b)).unwrap_or_default()
        } else {
            String::new()
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let path_string = canon.to_string_lossy().to_string();
        match db.upsert_file(
            folder_id,
            &path_string,
            &filename,
            &ext,
            metadata.len() as i64,
            modified,
            &content,
            category,
            category == "IMAGE",
            &sha,
        ) {
            Ok(_) => result.indexed += 1,
            Err(_) => result.errors += 1,
        }
    }
    db.audit(
        Some(user_id),
        "folder_scan",
        &root_canon.to_string_lossy(),
        &format!("indexed={} skipped={} errors={}", result.indexed, result.skipped, result.errors),
    );
    Ok(result)
}
