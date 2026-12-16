//! Поиск: `текст` — по имени файла, `#текст` — внутри всех файлов.

use crate::storage;
use std::path::Path;

const MAX_HITS: usize = 300;
const SNIPPET_CHARS: usize = 64;

#[derive(Clone)]
pub struct SearchHit {
    pub file: String,
    /// Номер строки (с 0).
    pub line_no: usize,
    pub snippet: String,
}

pub enum SearchMode<'a> {
    None,
    ByName(&'a str),
    InContent(&'a str),
}

pub fn parse(query: &str) -> SearchMode<'_> {
    let q = query.trim();
    if q.is_empty() {
        return SearchMode::None;
    }
    if let Some(rest) = q.strip_prefix('#') {
        let rest = rest.trim();
        if rest.is_empty() {
            SearchMode::None
        } else {
            SearchMode::InContent(rest)
        }
    } else {
        SearchMode::ByName(q)
    }
}

/// Возвращает байтовые диапазоны всех вхождений `needle` в `haystack` без учёта регистра.
/// Безопасно работает с кириллицей и любым UTF-8.
pub fn find_ci_ranges(haystack: &str, needle: &str) -> Vec<(usize, usize)> {
    let needle_low = needle.to_lowercase();
    if needle_low.is_empty() || haystack.is_empty() {
        return Vec::new();
    }
    let mut lower = String::with_capacity(haystack.len());
    // для каждого байта `lower` храним (начало, конец) исходного символа в `haystack`
    let mut map: Vec<(usize, usize)> = Vec::with_capacity(haystack.len());
    for (b, ch) in haystack.char_indices() {
        let end = b + ch.len_utf8();
        for lc in ch.to_lowercase() {
            let mut buf = [0u8; 4];
            let s = lc.encode_utf8(&mut buf);
            lower.push_str(s);
            for _ in 0..s.len() {
                map.push((b, end));
            }
        }
    }
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find(&needle_low) {
        let start = pos + rel;
        let end = start + needle_low.len();
        if start < map.len() && end > 0 && end <= map.len() {
            let orig_start = map[start].0;
            let orig_end = map[end - 1].1;
            out.push((orig_start, orig_end));
        }
        pos = end;
    }
    out
}

pub fn contains_ci(haystack: &str, needle: &str) -> bool {
    !find_ci_ranges(haystack, needle).is_empty()
}

pub fn search_content(
    folder: &Path,
    files: &[String],
    open_file: Option<&str>,
    open_text: &str,
    needle: &str,
) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    for file in files {
        let owned;
        let text = if open_file == Some(file.as_str()) {
            open_text
        } else {
            let Ok(s) = std::fs::read_to_string(storage::abs(folder, file)) else {
                continue;
            };
            owned = s;
            &owned
        };
        for (line_no, line) in text.lines().enumerate() {
            let ranges = find_ci_ranges(line, needle);
            if let Some(&(start, _)) = ranges.first() {
                hits.push(SearchHit {
                    file: file.clone(),
                    line_no,
                    snippet: make_snippet(line, start),
                });
                if hits.len() >= MAX_HITS {
                    return hits;
                }
            }
        }
    }
    hits
}

/// Короткий фрагмент строки вокруг найденного слова.
fn make_snippet(line: &str, match_byte: usize) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= SNIPPET_CHARS {
        return trimmed.to_string();
    }
    let lead = line.len() - line.trim_start().len();
    let rel_byte = match_byte.saturating_sub(lead).min(trimmed.len());
    let match_char = trimmed[..rel_byte].chars().count();
    let start_char = match_char.saturating_sub(20);
    let chars: Vec<char> = trimmed.chars().collect();
    let end_char = (start_char + SNIPPET_CHARS).min(chars.len());
    let mut s = String::new();
    if start_char > 0 {
        s.push('…');
    }
    s.extend(&chars[start_char..end_char]);
    if end_char < chars.len() {
        s.push('…');
    }
    s
}
