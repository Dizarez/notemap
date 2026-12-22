//! Редактор текста со встроенными картинками и подсветкой поиска.
//!
//! В файле картинка хранится обычной строкой `![](.images/имя.png)`.
//! В редакторе на её месте показывается само изображение.

use crate::search;
use crate::settings::{Palette, Settings};
use crate::storage;
use eframe::egui;
use egui::{Color32, CornerRadius, FontId, Sense, Stroke, TextureHandle, TextureOptions, Vec2, vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

enum CachedImage {
    Loaded(TextureHandle),
    Error(String),
}

#[derive(Default)]
pub struct EditorState {
    textures: HashMap<PathBuf, CachedImage>,
    /// Последний активный текстовый блок и позиция курсора в нём (в символах).
    last_cursor: Option<(usize, usize)>,
    /// Строка (с 0), к которой нужно прокрутить на этом кадре.
    pub scroll_to_line: Option<usize>,
    /// Картинка, открытая на просмотр крупно.
    lightbox: Option<PathBuf>,
}

impl EditorState {
    pub fn clear_cache(&mut self) {
        self.textures.clear();
        self.lightbox = None;
    }

    pub fn reset_file(&mut self) {
        self.last_cursor = None;
        self.lightbox = None;
    }

    fn get_texture<'a>(&'a mut self, ctx: &egui::Context, full_path: &Path) -> &'a CachedImage {
        let key = full_path.to_path_buf();
        self.textures.entry(key).or_insert_with(|| {
            match image::open(full_path) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let handle = ctx.load_texture(
                        format!("img:{}", full_path.display()),
                        color,
                        TextureOptions::LINEAR,
                    );
                    CachedImage::Loaded(handle)
                }
                Err(e) => CachedImage::Error(e.to_string()),
            }
        })
    }

    /// Вставляет ссылку `![](path)` в место последнего курсора (или в конец текста).
    pub fn insert_image_link(&mut self, text: &mut String, rel_path: &str) {
        let link = format!("![]({rel_path})");
        let byte_pos = self
            .last_cursor
            .and_then(|(seg, ch)| segment_char_to_byte(text, seg, ch))
            .unwrap_or(text.len());

        let mut ins = String::new();
        if byte_pos > 0 && !text[..byte_pos].ends_with('\n') {
            ins.push('\n');
        }
        ins.push_str(&link);
        if byte_pos < text.len() && !text[byte_pos..].starts_with('\n') {
            ins.push('\n');
        }
        text.insert_str(byte_pos, &ins);
        self.last_cursor = None;
    }
}

/// Если строка — ссылка на картинку (`![](path)` или `![alt](path)`), возвращает путь.
pub fn parse_image_line(line: &str) -> Option<&str> {
    let t = line.trim();
    let rest = t.strip_prefix("![")?;
    let (_, path_part) = rest.split_once("](")?;
    let path = path_part.strip_suffix(')')?;
    if path.is_empty() || path.contains(')') {
        return None;
    }
    Some(path)
}

struct ParsedDoc {
    /// N+1 текстовых кусков (до, между и после картинок).
    texts: Vec<String>,
    /// Был ли в исходном тексте этот кусок (или он пустая прокладка у края/между картинками).
    had: Vec<bool>,
    /// Начальный номер строки (с 0) каждого текстового куска.
    text_start_lines: Vec<usize>,
    /// N строк с картинками: (исходная строка, путь, номер строки).
    images: Vec<(String, String, usize)>,
}

fn split_doc(text: &str) -> ParsedDoc {
    let mut texts = Vec::new();
    let mut had = Vec::new();
    let mut text_start_lines = Vec::new();
    let mut images = Vec::new();

    let mut cur: Vec<&str> = Vec::new();
    let mut cur_start = 0usize;

    for (line_no, line) in text.split('\n').enumerate() {
        if let Some(path) = parse_image_line(line) {
            had.push(!cur.is_empty());
            texts.push(cur.join("\n"));
            text_start_lines.push(cur_start);
            cur.clear();
            images.push((line.to_string(), path.to_string(), line_no));
            cur_start = line_no + 1;
        } else {
            if cur.is_empty() {
                cur_start = line_no;
            }
            cur.push(line);
        }
    }
    had.push(!cur.is_empty());
    texts.push(cur.join("\n"));
    text_start_lines.push(cur_start);

    ParsedDoc { texts, had, text_start_lines, images }
}

fn rebuild_doc(doc: &ParsedDoc, edited_text: Option<usize>, delete_image: Option<usize>) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for i in 0..doc.texts.len() {
        if edited_text == Some(i) {
            if !doc.texts[i].is_empty() {
                // Если до правки блока не было (пустая прокладка у края/между картинками)
                // и пользователь нажал Enter, вставляем ровно 1 пустую строку, а не 2.
                if !doc.had[i] && doc.texts[i] == "\n" {
                    parts.push("");
                } else {
                    parts.push(&doc.texts[i]);
                }
            }
        } else if doc.had[i] {
            parts.push(&doc.texts[i]);
        }
        if i < doc.images.len() && delete_image != Some(i) {
            parts.push(&doc.images[i].0);
        }
    }
    parts.join("\n")
}

/// Переводит `(номер_текстового_блока, смещение_в_символах)` в байтовый индекс в `text`.
fn segment_char_to_byte(text: &str, seg_idx: usize, char_offset: usize) -> Option<usize> {
    let mut cur_seg = 0usize;
    let mut seg_start: Option<usize> = None;
    let mut offset = 0usize;
    let mut seg_end = 0usize;

    for part in text.split('\n') {
        let part_start = offset;
        let part_end = part_start + part.len();
        if parse_image_line(part).is_some() {
            if cur_seg == seg_idx {
                let start = seg_start.unwrap_or(part_start);
                let end = if seg_start.is_some() { seg_end } else { part_start };
                let slice = &text[start..end];
                let rel = slice.char_indices().nth(char_offset).map(|(b, _)| b).unwrap_or(slice.len());
                return Some(start + rel);
            }
            cur_seg += 1;
            seg_start = None;
        } else {
            if seg_start.is_none() {
                seg_start = Some(part_start);
            }
            seg_end = part_end;
        }
        offset = part_end + 1; // +1 за '\n'
    }
    if cur_seg == seg_idx {
        let start = seg_start.unwrap_or(text.len());
        let end = if seg_start.is_some() { seg_end } else { text.len() };
        let slice = &text[start..end];
        let rel = slice.char_indices().nth(char_offset).map(|(b, _)| b).unwrap_or(slice.len());
        return Some(start + rel);
    }
    None
}

/// Считает LayoutJob с подсветкой совпадений поиска.
fn make_layout_job(
    text: &str,
    font: FontId,
    text_color: Color32,
    highlight: Option<(&str, Color32)>,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.break_on_newline = true;

    let normal = egui::TextFormat::simple(font.clone(), text_color);
    let Some((needle, hl_bg)) = highlight.filter(|(n, _)| !n.is_empty()) else {
        job.append(text, 0.0, normal);
        return job;
    };
    let ranges = search::find_ci_ranges(text, needle);
    if ranges.is_empty() {
        job.append(text, 0.0, normal);
        return job;
    }
    let mut hl = egui::TextFormat::simple(font, text_color);
    hl.background = hl_bg;

    let mut last = 0;
    for (s, e) in ranges {
        if s < last || e > text.len() || s > e {
            continue;
        }
        if s > last {
            job.append(&text[last..s], 0.0, normal.clone());
        }
        job.append(&text[s..e], 0.0, hl.clone());
        last = e;
    }
    if last < text.len() {
        job.append(&text[last..], 0.0, normal);
    }
    job
}

/// Индекс символа в начале `local_line`-й строки (с 0).
fn char_index_of_line(text: &str, local_line: usize) -> usize {
    let mut chars = 0;
    for (i, line) in text.split('\n').enumerate() {
        if i == local_line {
            return chars;
        }
        chars += line.chars().count() + 1;
    }
    chars
}

/// Показывает редактор открытого файла. Возвращает true, если текст изменился.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    folder: &Path,
    file_key: &str,
    text: &mut String,
    state: &mut EditorState,
    settings: &Settings,
    pal: &Palette,
    highlight: Option<&str>,
) -> bool {
    let font = settings.editor_font();
    let text_color = pal.text;
    let hl_bg = pal.highlight;
    let mut changed = false;

    let has_images = text.split('\n').any(|l| parse_image_line(l).is_some());

    egui::ScrollArea::vertical()
        .id_salt(("editor_scroll", file_key))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail = ui.available_size();
            let scroll_target = state.scroll_to_line.take();

            if !has_images {
                // Быстрый путь: файл без картинок — один TextEdit на всю область.
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let job = make_layout_job(
                        buf.as_str(),
                        font.clone(),
                        text_color,
                        highlight.map(|n| (n, hl_bg)),
                        wrap_width,
                    );
                    ui.painter().layout_job(job)
                };
                let id = ui.scope_id().with(("edit_plain", file_key));
                let out = egui::TextEdit::multiline(text)
                    .id(id)
                    .font(font.clone())
                    .desired_width(f32::INFINITY)
                    .min_size(avail)
                    .frame(egui::Frame::NONE)
                    .lock_focus(true)
                    .hint_text("Начни писать…")
                    .layouter(&mut layouter)
                    .show(ui);

                if out.response.changed() {
                    changed = true;
                }
                if let Some(range) = out.cursor_range {
                    state.last_cursor = Some((0, range.primary.index.into()));
                }
                if let Some(target_line) = scroll_target {
                    let cidx = char_index_of_line(text, target_line);
                    let r = out.galley.pos_from_cursor(egui::text::CCursor::new(cidx));
                    let screen_r = r.translate(out.galley_pos.to_vec2());
                    ui.scroll_to_rect(screen_r.expand(24.0), Some(egui::Align::Center));
                }
                return;
            }

            // Файл с картинками: чередуем текстовые блоки и сами изображения.
            let mut doc = split_doc(text);
            let mut edited_idx: Option<usize> = None;
            let mut delete_img: Option<usize> = None;
            let mut retry_img: Option<PathBuf> = None;
            let total_texts = doc.texts.len();

            for i in 0..total_texts {
                let is_last = i + 1 == total_texts;
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let job = make_layout_job(
                        buf.as_str(),
                        font.clone(),
                        text_color,
                        highlight.map(|n| (n, hl_bg)),
                        wrap_width,
                    );
                    ui.painter().layout_job(job)
                };
                let id = ui.scope_id().with(("edit_seg", file_key, i));
                let min_h = if is_last {
                    ui.available_height().max(80.0)
                } else {
                    font.size * 1.4
                };
                let rows = if is_last { 4 } else { 1 };
                let out = egui::TextEdit::multiline(&mut doc.texts[i])
                    .id(id)
                    .font(font.clone())
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows)
                    .min_size(vec2(avail.x, min_h))
                    .frame(egui::Frame::NONE)
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui);

                if out.response.changed() {
                    edited_idx = Some(i);
                }
                if let Some(range) = out.cursor_range {
                    state.last_cursor = Some((i, range.primary.index.into()));
                }
                if let Some(target_line) = scroll_target {
                    let start = doc.text_start_lines[i];
                    let lines_in_seg = doc.texts[i].split('\n').count();
                    if target_line >= start && target_line < start + lines_in_seg {
                        let cidx = char_index_of_line(&doc.texts[i], target_line - start);
                        let r = out.galley.pos_from_cursor(egui::text::CCursor::new(cidx));
                        let screen_r = r.translate(out.galley_pos.to_vec2());
                        ui.scroll_to_rect(screen_r.expand(24.0), Some(egui::Align::Center));
                    }
                }

                // Картинка после этого текстового блока
                if i < doc.images.len() {
                    let (_, img_rel, img_line) = &doc.images[i];
                    let full = storage::abs(folder, img_rel);
                    let max_w = (avail.x - 16.0).clamp(120.0, 900.0);
                    let max_size = vec2(max_w, 460.0);

                    ui.add_space(4.0);
                    let resp = match state.get_texture(ui.ctx(), &full) {
                        CachedImage::Loaded(tex) => {
                            let img_resp = ui.add(
                                egui::Image::new(tex)
                                    .max_size(max_size)
                                    .corner_radius(CornerRadius::same(6))
                                    .sense(Sense::click()),
                            );
                            ui.painter().rect_stroke(
                                img_resp.rect,
                                CornerRadius::same(6),
                                Stroke::new(1.0, pal.node_stroke.gamma_multiply(0.5)),
                                egui::StrokeKind::Inside,
                            );
                            if img_resp.double_clicked() {
                                state.lightbox = Some(full.clone());
                            }
                            img_resp.on_hover_text(format!("{img_rel} (ПКМ — меню, двойной клик — крупно)"))
                        }
                        CachedImage::Error(err) => {
                            let err_h = (settings.ui_size() * 1.8).round().max(26.0);
                            let r = ui.add_sized(
                                [max_w, err_h],
                                egui::Button::new(format!("🖼 Не удалось загрузить {img_rel}: {err}"))
                                    .truncate()
                                    .sense(Sense::click()),
                            );
                            if r.clicked() {
                                retry_img = Some(full.clone());
                            }
                            r.on_hover_text("Нажми, чтобы попробовать загрузить снова")
                        }
                    };
                    if scroll_target == Some(*img_line) {
                        ui.scroll_to_rect(resp.rect.expand(24.0), Some(egui::Align::Center));
                    }
                    resp.context_menu(|ui| {
                        if ui.button("🔍 Показать крупно").clicked() {
                            state.lightbox = Some(full.clone());
                            ui.close();
                        }
                        if ui.button("🔄 Перезагрузить").clicked() {
                            retry_img = Some(full.clone());
                            ui.close();
                        }
                        if ui.button("🗑 Удалить из текста").clicked() {
                            delete_img = Some(i);
                            ui.close();
                        }
                    });
                    ui.add_space(4.0);
                }
            }

            if let Some(p) = retry_img {
                state.textures.remove(&p);
            }
            if edited_idx.is_some() || delete_img.is_some() {
                *text = rebuild_doc(&doc, edited_idx, delete_img);
                changed = true;
            }
        });

    // Просмотр картинки крупно
    if let Some(path) = state.lightbox.clone() {
        let mut keep_open = true;
        egui::Modal::new(egui::Id::unique("img_lightbox")).show(ui.ctx(), |ui| {
            if let CachedImage::Loaded(tex) = state.get_texture(ui.ctx(), &path) {
                let screen = ui.ctx().content_rect().size();
                let limit = Vec2::new((screen.x * 0.85).max(200.0), (screen.y * 0.8).max(200.0));
                let r = ui.add(egui::Image::new(tex).max_size(limit).sense(Sense::click()));
                if r.clicked() {
                    keep_open = false;
                }
            }
            ui.horizontal(|ui| {
                ui.weak(path.file_name().and_then(|s| s.to_str()).unwrap_or(""));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Закрыть").clicked() {
                        keep_open = false;
                    }
                });
            });
        });
        if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) || !keep_open {
            state.lightbox = None;
        }
    }

    changed
}

/// Проверяет, вставил ли пользователь картинку из буфера (Ctrl+V).
pub fn take_pasted_image(ctx: &egui::Context) -> Option<Arc<egui::ColorImage>> {
    ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::PasteImage(img) => Some(img.clone()),
            _ => None,
        })
    })
}
