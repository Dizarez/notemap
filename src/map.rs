//! Карта: карточки-файлы, которые можно двигать и соединять стрелками.

use eframe::egui;
use egui::{Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::settings::Palette;
use crate::storage::display_name;

const NODE_H: f32 = 40.0;
const NODE_MIN_W: f32 = 120.0;
const FONT: f32 = 15.0;

/// То, что хранится в map.json.
#[derive(Default, Serialize, Deserialize)]
pub struct MapData {
    /// имя файла -> позиция левого верхнего угла карточки
    pub nodes: BTreeMap<String, [f32; 2]>,
    /// стрелки: (откуда, куда)
    pub edges: Vec<(String, String)>,
}

impl MapData {
    /// Убирает карточки удалённых файлов и добавляет новые. Возвращает true, если что-то изменилось.
    pub fn sync_with_files(&mut self, files: &[String]) -> bool {
        let before = (self.nodes.len(), self.edges.len());
        self.nodes.retain(|k, _| files.contains(k));
        self.edges
            .retain(|(a, b)| self.nodes.contains_key(a) && self.nodes.contains_key(b) && a != b);

        let base_y = self
            .nodes
            .values()
            .map(|p| p[1] + NODE_H + 40.0)
            .fold(None, |m: Option<f32>, y| Some(m.map_or(y, |m| m.max(y))))
            .unwrap_or(0.0);
        let mut added = 0;
        for f in files {
            if !self.nodes.contains_key(f) {
                let (col, row) = (added % 4, added / 4);
                self.nodes
                    .insert(f.clone(), [col as f32 * 180.0, base_y + row as f32 * 80.0]);
                added += 1;
            }
        }
        added > 0 || before != (self.nodes.len(), self.edges.len())
    }

    /// Папка переименована/перемещена: меняем префикс у всех путей внутри.
    pub fn rename_dir(&mut self, old_dir: &str, new_dir: &str) {
        let pre = format!("{old_dir}/");
        let fix = |s: &str| -> Option<String> { s.strip_prefix(&pre).map(|rest| format!("{new_dir}/{rest}")) };
        let keys: Vec<String> = self.nodes.keys().filter(|k| k.starts_with(&pre)).cloned().collect();
        for k in keys {
            if let (Some(p), Some(n)) = (self.nodes.remove(&k), fix(&k)) {
                self.nodes.insert(n, p);
            }
        }
        for (a, b) in &mut self.edges {
            if let Some(n) = fix(a) {
                *a = n;
            }
            if let Some(n) = fix(b) {
                *b = n;
            }
        }
    }

    pub fn rename(&mut self, old: &str, new: &str) {
        if let Some(p) = self.nodes.remove(old) {
            self.nodes.insert(new.to_string(), p);
        }
        for (a, b) in &mut self.edges {
            if a == old {
                *a = new.to_string();
            }
            if b == old {
                *b = new.to_string();
            }
        }
    }
}

/// Состояние просмотра карты (не сохраняется в файл).
pub struct MapView {
    pan: Vec2,
    zoom: f32,
    edge_from: Option<String>,
    menu_target: MenuTarget,
    /// Точка карты, где открыли контекстное меню.
    menu_world_pos: [f32; 2],
    /// Если задано — на следующем кадре карта центрируется на этом файле.
    pub focus_on: Option<String>,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            edge_from: None,
            menu_target: MenuTarget::Empty,
            menu_world_pos: [0.0, 0.0],
            focus_on: None,
        }
    }
}

#[derive(Clone)]
enum MenuTarget {
    Empty,
    Edge(usize),
}

#[derive(Default)]
pub struct MapOutput {
    /// Карта изменилась — её надо сохранить.
    pub changed: bool,
    /// Пользователь кликнул по файлу.
    pub open: Option<String>,
    /// Попросили удалить файл.
    pub delete: Option<String>,
    /// Попросили переименовать файл.
    pub rename: Option<String>,
    /// Попросили создать файл в этой точке карты.
    pub new_file_at: Option<[f32; 2]>,
}

pub fn show(
    ui: &mut egui::Ui,
    map: &mut MapData,
    view: &mut MapView,
    current: Option<&str>,
    pal: &Palette,
    show_hint: bool,
) -> MapOutput {
    let mut out = MapOutput::default();
    let (canvas, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let area = canvas.rect;
    let pointer = ui.input(|i| i.pointer.latest_pos());

    // ---- центрирование на файле ----
    if let Some(f) = view.focus_on.take() {
        if let Some(p) = map.nodes.get(&f) {
            let font0 = FontId::proportional(FONT * view.zoom);
            let w = painter
                .layout_no_wrap(display_name(&f).to_string(), font0, Color32::WHITE)
                .size()
                .x;
            let node_w = (w / view.zoom + 28.0).max(NODE_MIN_W);
            view.pan = -(vec2(p[0] + node_w / 2.0, p[1] + NODE_H / 2.0)) * view.zoom;
        }
    }

    // ---- перемещение холста ----
    if canvas.dragged() {
        view.pan += canvas.drag_delta();
    }

    let mut zoom = view.zoom;
    let mut origin = area.center() + view.pan;
    let mut font = FontId::proportional(FONT * zoom);

    // прямоугольник карточки на экране
    let calc_node_rect = |name: &str, p: [f32; 2], origin: Pos2, zoom: f32, font: &FontId| -> Rect {
        let w = painter
            .layout_no_wrap(display_name(name).to_string(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let size = vec2((w + 28.0 * zoom).max(NODE_MIN_W * zoom), NODE_H * zoom);
        Rect::from_min_size(origin + vec2(p[0], p[1]) * zoom, size)
    };

    // ---- взаимодействие с карточками ----
    let names: Vec<String> = map.nodes.keys().cloned().collect();
    let mut hovered_node = false;
    let mut hovered_card: Option<String> = None;
    let kb_busy = ui.ctx().egui_wants_keyboard_input();
    for name in &names {
        let rect = calc_node_rect(name, map.nodes[name], origin, zoom, &font);
        let id = ui.scope_id().with(("node", name));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        let handle = Rect::from_center_size(pos2(rect.right(), rect.center().y), Vec2::splat(16.0 * zoom.max(0.6)));
        let hresp = ui.interact(handle, id.with("handle"), Sense::drag());

        if resp.hovered() {
            hovered_node = true;
            hovered_card = Some(name.clone());
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            let d = resp.drag_delta() / zoom;
            if let Some(p) = map.nodes.get_mut(name) {
                p[0] += d.x;
                p[1] += d.y;
            }
        }
        if resp.drag_stopped() {
            out.changed = true;
        }
        if resp.clicked() {
            out.open = Some(name.clone());
        }
        if resp.hovered() && !kb_busy && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
            out.delete = Some(name.clone());
        }
        resp.context_menu(|ui| {
            if ui.button("Открыть").clicked() {
                out.open = Some(name.clone());
                ui.close();
            }
            if ui.button("Переименовать").clicked() {
                out.rename = Some(name.clone());
                ui.close();
            }
            if ui.button("Удалить все стрелки этого файла").clicked() {
                map.edges.retain(|(a, b)| a != name && b != name);
                out.changed = true;
                ui.close();
            }
            ui.separator();
            if ui.button("🗑 Удалить файл").clicked() {
                out.delete = Some(name.clone());
                ui.close();
            }
        });

        // проведение стрелки
        if hresp.hovered() || hresp.dragged() {
            hovered_node = true;
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if hresp.drag_started() {
            view.edge_from = Some(name.clone());
        }
        if hresp.drag_stopped() {
            if let (Some(from), Some(ptr)) = (view.edge_from.take(), pointer) {
                // rfind — верхняя видимая карточка при наложении
                let target = names
                    .iter()
                    .rfind(|n| **n != from && calc_node_rect(n, map.nodes[*n], origin, zoom, &font).contains(ptr));
                if let Some(to) = target {
                    let edge = (from, to.clone());
                    if !map.edges.contains(&edge) {
                        map.edges.push(edge);
                        out.changed = true;
                    }
                }
            }
        }
    }

    // ---- масштаб (только когда курсор реально над картой, не над окнами/меню) ----
    if canvas.hovered() || hovered_node {
        if let Some(ptr) = pointer {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = pinch * (scroll * 0.0015).exp();
            if (factor - 1.0).abs() > 1e-4 {
                let world = (ptr - origin) / view.zoom;
                view.zoom = (view.zoom * factor).clamp(0.2, 3.0);
                view.pan = ptr - area.center() - world * view.zoom;
                zoom = view.zoom;
                origin = area.center() + view.pan;
                font = FontId::proportional(FONT * zoom);
            }
        }
    }

    // актуальные прямоугольники после перетаскивания и масштаба
    let rects: BTreeMap<&str, Rect> = map
        .nodes
        .iter()
        .map(|(n, p)| (n.as_str(), calc_node_rect(n, *p, origin, zoom, &font)))
        .collect();

    // ---- поиск стрелки под курсором ----
    let edge_under_pointer = pointer.filter(|_| !hovered_node && canvas.hovered()).and_then(|ptr| {
        map.edges.iter().position(|(a, b)| {
            let (Some(ra), Some(rb)) = (rects.get(a.as_str()), rects.get(b.as_str())) else {
                return false;
            };
            let has_reverse = map.edges.iter().any(|(x, y)| x == b && y == a);
            let (pa, pb) = edge_points(*ra, *rb, has_reverse, zoom);
            dist_to_segment(ptr, pa, pb) < 6.0
        })
    });

    if canvas.secondary_clicked() {
        if let Some(ptr) = pointer {
            let w = (ptr - origin) / zoom;
            view.menu_world_pos = [w.x - NODE_MIN_W / 2.0, w.y - NODE_H / 2.0];
        }
        view.menu_target = match edge_under_pointer {
            Some(i) => MenuTarget::Edge(i),
            None => MenuTarget::Empty,
        };
    }
    canvas.context_menu(|ui| match view.menu_target.clone() {
        MenuTarget::Edge(i) => {
            if ui.button("Удалить стрелку").clicked() {
                if i < map.edges.len() {
                    map.edges.remove(i);
                    out.changed = true;
                }
                ui.close();
            }
        }
        MenuTarget::Empty => {
            if ui.button("➕ Новый файл здесь").clicked() {
                out.new_file_at = Some(view.menu_world_pos);
                ui.close();
            }
            if ui.button("Сбросить вид").clicked() {
                view.pan = Vec2::ZERO;
                view.zoom = 1.0;
                ui.close();
            }
        }
    });

    // ---- рисование ----
    painter.rect_filled(area, 0.0, pal.bg);
    draw_grid(&painter, area, origin, zoom, pal.weak.gamma_multiply(0.3));

    let edge_hover = Color32::from_rgb(240, 80, 70);
    for (i, (a, b)) in map.edges.iter().enumerate() {
        let (Some(ra), Some(rb)) = (rects.get(a.as_str()), rects.get(b.as_str())) else {
            continue;
        };
        let has_reverse = map.edges.iter().any(|(x, y)| x == b && y == a);
        let (pa, pb) = edge_points(*ra, *rb, has_reverse, zoom);
        let color = if edge_under_pointer == Some(i) { edge_hover } else { pal.accent2 };
        draw_arrow(&painter, pa, pb, color, zoom, pal.glow);
    }

    // временная стрелка, пока тянем
    if let (Some(from), Some(ptr)) = (&view.edge_from, pointer) {
        if let Some(r) = rects.get(from.as_str()) {
            let start = pos2(r.right(), r.center().y);
            draw_arrow(&painter, start, ptr, pal.accent, zoom, pal.glow);
        }
    }

    let radius = 6.0 * zoom;
    let small = FontId::proportional((11.0 * zoom).max(6.0));
    for (name, rect) in &rects {
        let is_current = current == Some(*name);
        let hovered = hovered_card.as_deref() == Some(*name);
        let fill = if hovered { pal.node_hover } else { pal.node };
        let stroke_color = if is_current { pal.accent } else { pal.node_stroke };
        if pal.glow {
            // неоновое свечение: несколько полупрозрачных обводок
            let strength = if is_current || hovered { 1.0 } else { 0.55 };
            for k in 1..=4 {
                let e = k as f32 * 2.5 * zoom.max(0.5);
                let a = strength * 0.22 / k as f32;
                painter.rect_stroke(
                    rect.expand(e),
                    radius + e,
                    Stroke::new(2.5 * zoom.max(0.5), stroke_color.gamma_multiply(a)),
                    StrokeKind::Middle,
                );
            }
        }
        painter.rect_filled(*rect, radius, fill);
        let width = if is_current || pal.glow { 2.0 } else { 1.0 } * zoom.max(0.5);
        painter.rect_stroke(*rect, radius, Stroke::new(width, stroke_color), StrokeKind::Inside);
        painter.text(rect.center(), Align2::CENTER_CENTER, display_name(name), font.clone(), pal.text);
        // папка — мелким шрифтом над карточкой
        let dir = crate::storage::parent(name);
        if !dir.is_empty() {
            painter.text(
                rect.left_top() + vec2(4.0 * zoom, -2.0 * zoom),
                Align2::LEFT_BOTTOM,
                format!("📁 {dir}"),
                small.clone(),
                pal.weak,
            );
        }
        // ручка для стрелки
        let hc = pos2(rect.right(), rect.center().y);
        painter.circle_filled(hc, 5.0 * zoom.max(0.6), pal.accent);
    }

    if show_hint {
        painter.text(
            area.left_bottom() + vec2(8.0, -6.0),
            Align2::LEFT_BOTTOM,
            "Клик — открыть · тяни карточку — переместить · тяни за точку справа — стрелка · ПКМ — меню (удалить, создать) · колесо — масштаб",
            FontId::proportional(12.0),
            pal.weak,
        );
    }

    if map.nodes.is_empty() {
        painter.text(
            area.center(),
            Align2::CENTER_CENTER,
            "В папке нет .txt файлов",
            FontId::proportional(16.0),
            pal.weak,
        );
    }

    out
}

/// Точки начала и конца стрелки — на границах карточек.
/// Если есть встречная стрелка, смещаем обе вбок, чтобы не накладывались.
fn edge_points(a: Rect, b: Rect, offset_side: bool, zoom: f32) -> (Pos2, Pos2) {
    let mut pa = border_point(a, b.center());
    let mut pb = border_point(b, a.center());
    if offset_side {
        let v = b.center() - a.center();
        if v.length_sq() > 1e-4 {
            let d = v.normalized();
            let shift = vec2(-d.y, d.x) * (6.0 * zoom.max(0.5));
            pa += shift;
            pb += shift;
        }
    }
    (pa, pb)
}

fn border_point(r: Rect, toward: Pos2) -> Pos2 {
    let c = r.center();
    let d = toward - c;
    if d.length_sq() < 1e-6 {
        return c;
    }
    let sx = if d.x.abs() > 1e-6 { r.width() / 2.0 / d.x.abs() } else { f32::INFINITY };
    let sy = if d.y.abs() > 1e-6 { r.height() / 2.0 / d.y.abs() } else { f32::INFINITY };
    c + d * sx.min(sy).min(1.0)
}

fn draw_arrow(painter: &egui::Painter, a: Pos2, b: Pos2, color: Color32, zoom: f32, glow: bool) {
    let v = b - a;
    if v.length() < 1.0 {
        return;
    }
    let dir = v.normalized();
    let size = 11.0 * zoom.max(0.5);
    let base = b - dir * size;
    let w = 2.0 * zoom.max(0.5);
    if glow {
        for k in 1..=3 {
            painter.line_segment([a, base], Stroke::new(w + k as f32 * 3.0 * zoom.max(0.5), color.gamma_multiply(0.18 / k as f32)));
        }
    }
    painter.line_segment([a, base], Stroke::new(w, color));
    let perp = vec2(-dir.y, dir.x) * size * 0.5;
    painter.add(Shape::convex_polygon(vec![b, base + perp, base - perp], color, Stroke::NONE));
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t).distance(p)
}

fn draw_grid(painter: &egui::Painter, area: Rect, origin: Pos2, zoom: f32, color: Color32) {
    let mut step = 40.0 * zoom;
    if step <= 0.1 {
        return;
    }
    while step < 24.0 {
        step *= 2.0;
    }
    let start_x = origin.x - ((origin.x - area.left()) / step).floor() * step;
    let start_y = origin.y - ((origin.y - area.top()) / step).floor() * step;
    let mut x = start_x;
    while x < area.right() {
        let mut y = start_y;
        while y < area.bottom() {
            painter.circle_filled(pos2(x, y), 1.2, color);
            y += step;
        }
        x += step;
    }
}
