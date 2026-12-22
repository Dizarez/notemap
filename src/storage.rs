//! Чтение/запись файлов на диске.
//!
//! Все пути внутри приложения — относительные, от корня открытой папки,
//! с разделителем `/` (например `Работа/Планы.txt`). Пустая строка — корень.

use crate::i18n::Lang;
use crate::map::MapData;
use std::path::{Path, PathBuf};

/// Служебный файл с расположением карточек и стрелками.
pub const MAP_FILE: &str = "map.json";
/// Скрытая папка с картинками.
pub const IMAGES_DIR: &str = ".images";
const EXT: &str = "txt";
pub const IMAGE_EXTS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// Папка в дереве файлов.
#[derive(Default, Clone)]
pub struct Dir {
    /// относительный путь ("" — корень)
    pub path: String,
    pub dirs: Vec<Dir>,
    /// относительные пути файлов
    pub files: Vec<String>,
}

impl Dir {
    pub fn all_files(&self, out: &mut Vec<String>) {
        out.extend(self.files.iter().cloned());
        for d in &self.dirs {
            d.all_files(out);
        }
    }
    pub fn all_dirs(&self, out: &mut Vec<String>) {
        for d in &self.dirs {
            out.push(d.path.clone());
            d.all_dirs(out);
        }
    }
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") }
}

/// Последний компонент пути.
pub fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Папка, в которой лежит путь ("" — корень).
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map(|(p, _)| p).unwrap_or("")
}

/// Имя без расширения — то, что видит пользователь.
pub fn display_name(path: &str) -> &str {
    let base = base_name(path);
    Path::new(base).file_stem().and_then(|s| s.to_str()).unwrap_or(base)
}

/// Безопасно собирает абсолютный путь внутри `folder` (без выхода через `..` или буквы дисков).
/// На Linux сохраняет допустимые имена с `:` (например `10:30.txt`).
pub fn abs(folder: &Path, rel: &str) -> PathBuf {
    let mut p = folder.to_path_buf();
    for part in rel.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            continue;
        }
        let is_drive_prefix = part.len() == 2
            && part.as_bytes()[1] == b':'
            && part.as_bytes()[0].is_ascii_alphabetic();
        if is_drive_prefix || (cfg!(windows) && part.contains(':')) {
            continue;
        }
        p.push(part);
    }
    p
}

/// Проверяет, указывают ли два пути на один и тот же существующий объект на диске
/// (нужно для безопасного переименования со сменой регистра: на NTFS вернёт `true`,
/// а для двух разных файлов `a.txt` и `A.txt` на Linux ext4 — `false`).
pub fn is_same_disk_entry(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return ma.dev() == mb.dev() && ma.ino() == mb.ino();
        }
        false
    }
    #[cfg(not(unix))]
    {
        if let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) {
            return ca == cb;
        }
        false
    }
}

/// Читает текстовый файл и приводит Windows-переносы `\r\n` к `\n`.
pub fn read_text(path: &Path) -> std::io::Result<String> {
    let s = std::fs::read_to_string(path)?;
    if s.contains('\r') {
        Ok(s.replace("\r\n", "\n").replace('\r', ""))
    } else {
        Ok(s)
    }
}

/// Атомарная запись через временный файл (защита от обнуления при внезапном падении).
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let Some(dir) = path.parent() else {
        return std::fs::write(path, data);
    };
    let tmp = dir.join(format!(".notemap-{}.tmp", std::process::id()));
    if let Err(e) = std::fs::write(&tmp, data) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(path, data)?;
    }
    Ok(())
}

/// Считает реальное число файлов/папок внутри директории на диске (включая скрытые и не-`.txt`).
pub fn count_disk_entries(dir: &Path) -> std::io::Result<usize> {
    count_disk_entries_inner(dir, 0)
}

fn count_disk_entries_inner(dir: &Path, depth: usize) -> std::io::Result<usize> {
    if depth > 32 {
        return Ok(0);
    }
    let mut total = 0usize;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        total += 1;
        if entry.file_type().is_ok_and(|ft| ft.is_dir()) {
            total += count_disk_entries_inner(&entry.path(), depth + 1).unwrap_or(0);
        }
    }
    Ok(total)
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Рекурсивно читает папку: подпапки и .txt файлы (скрытые пропускаются).
pub fn scan(folder: &Path) -> Dir {
    scan_dir(folder, String::new(), 0)
}

fn scan_dir(abs_dir: &Path, rel: String, depth: usize) -> Dir {
    let mut dir = Dir { path: rel.clone(), ..Default::default() };
    if depth > 32 {
        return dir;
    }
    let Ok(entries) = std::fs::read_dir(abs_dir) else { return dir };
    for e in entries.flatten() {
        let Ok(name) = e.file_name().into_string() else { continue };
        if is_hidden(&name) {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            dir.dirs.push(scan_dir(&e.path(), join(&rel, &name), depth + 1));
        } else if ft.is_file()
            && Path::new(&name)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(EXT))
        {
            dir.files.push(join(&rel, &name));
        }
    }
    dir.dirs.sort_by_key(|d| base_name(&d.path).to_lowercase());
    dir.files.sort_by_key(|f| base_name(f).to_lowercase());
    dir
}

fn is_windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    )
}

fn check_name(name: &str, lang: Lang) -> Result<(), String> {
    let t = lang.tr();
    if name.is_empty() {
        return Err(t.err_empty_name.into());
    }
    if name.chars().any(|c| c.is_control())
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || name.starts_with('.')
        || name.ends_with('.')
    {
        return Err(t.err_invalid_chars.into());
    }
    if is_windows_reserved(name) {
        return Err(t.err_windows_reserved.into());
    }
    Ok(())
}

/// Превращает введённое пользователем имя в имя файла с .txt.
pub fn file_name_from_input(input: &str, lang: Lang) -> Result<String, String> {
    let name = input.trim();
    let name = name
        .strip_suffix(".txt")
        .or_else(|| name.strip_suffix(".TXT"))
        .unwrap_or(name)
        .trim();
    check_name(name, lang)?;
    Ok(format!("{name}.{EXT}"))
}

pub fn dir_name_from_input(input: &str, lang: Lang) -> Result<String, String> {
    let name = input.trim();
    check_name(name, lang)?;
    Ok(name.to_string())
}

pub fn load_map(folder: &Path) -> MapData {
    std::fs::read_to_string(folder.join(MAP_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_map(folder: &Path, map: &MapData) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(map)?;
    write_atomic(&folder.join(MAP_FILE), json.as_bytes())
}

// ---------- картинки ----------

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Свободное имя в папке картинок: name.ext, name-2.ext, ...
fn free_image_name(folder: &Path, stem: &str, ext: &str) -> String {
    let dir = folder.join(IMAGES_DIR);
    let stem: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let stem = if stem.is_empty() { "image".to_string() } else { stem };
    let mut name = format!("{stem}.{ext}");
    let mut i = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}-{i}.{ext}");
        i += 1;
    }
    name
}

/// Копирует картинку в .images. Возвращает относительный путь для ссылки.
pub fn import_image(folder: &Path, src: &Path) -> Result<String, String> {
    std::fs::create_dir_all(folder.join(IMAGES_DIR)).map_err(|e| e.to_string())?;
    // если картинка уже лежит в .images и имя безопасно для ссылки — просто ссылаемся на неё
    if let (Ok(a), Ok(b)) = (src.parent().unwrap_or(src).canonicalize(), folder.join(IMAGES_DIR).canonicalize())
        && a == b
        && let Some(n) = src.file_name().and_then(|n| n.to_str())
        && !n.contains(')')
    {
        return Ok(format!("{IMAGES_DIR}/{n}"));
    }
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("png").to_lowercase();
    let name = free_image_name(folder, stem, &ext);
    std::fs::copy(src, folder.join(IMAGES_DIR).join(&name)).map_err(|e| e.to_string())?;
    Ok(format!("{IMAGES_DIR}/{name}"))
}

/// Сохраняет картинку из буфера обмена как PNG.
pub fn save_pasted_image(
    folder: &Path,
    img: &eframe::egui::ColorImage,
    lang: Lang,
) -> Result<String, String> {
    std::fs::create_dir_all(folder.join(IMAGES_DIR)).map_err(|e| e.to_string())?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = free_image_name(folder, &format!("paste-{secs}"), "png");
    let [w, h] = img.resolution();
    let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let buf = image::RgbaImage::from_raw(w as u32, h as u32, bytes)
        .ok_or(lang.tr().err_corrupted_image)?;
    buf.save(folder.join(IMAGES_DIR).join(&name)).map_err(|e| e.to_string())?;
    Ok(format!("{IMAGES_DIR}/{name}"))
}
