#![cfg_attr(windows, windows_subsystem = "windows")] // без консольного окна на Windows

mod editor;
mod i18n;
mod map;
mod search;
mod settings;
mod storage;

use eframe::egui;
use egui::{Color32, CornerRadius, Key, KeyboardShortcut, Modifiers, Sense, Stroke, vec2};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use editor::EditorState;
use map::{MapData, MapView};
use search::{SearchHit, SearchMode};
use settings::{Palette, Settings};
use storage::Dir;

const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NoteMap")
        .with_inner_size([1100.0, 720.0])
        .with_min_inner_size([520.0, 360.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "NoteMap",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Editor,
    Map,
}

/// Элемент, который перетаскивают в дереве файлов.
#[derive(Clone)]
enum DragItem {
    File(String),
    Dir(String),
}

impl DragItem {
    fn path(&self) -> &str {
        match self {
            DragItem::File(p) | DragItem::Dir(p) => p,
        }
    }
    fn label(&self) -> String {
        match self {
            DragItem::File(p) => format!("📝 {}", storage::display_name(p)),
            DragItem::Dir(p) => format!("📁 {}", storage::base_name(p)),
        }
    }
    fn can_move_to(&self, target_dir: &str) -> bool {
        let p = self.path();
        if storage::parent(p) == target_dir {
            return false;
        }
        if let DragItem::Dir(d) = self
            && (target_dir == d || target_dir.starts_with(&format!("{d}/")))
        {
            return false;
        }
        true
    }
}

/// Действия из дерева файлов (собираются за кадр, выполняются после отрисовки).
enum TreeAction {
    Open(String),
    OpenAtLine(String, usize),
    FocusOnMap(String),
    NewFile(String),
    NewDir(String),
    RenameFile(String),
    RenameDir(String),
    DeleteFile(String),
    DeleteDir(String),
    MoveFile { file: String, target_dir: String },
    MoveDir { dir: String, target_dir: String },
}

/// Диалоги, которые показываются поверх окна.
enum Dialog {
    None,
    NewFile { dir: String, name: String, pos: Option<[f32; 2]> },
    NewDir { parent: String, name: String },
    RenameFile { old: String, name: String },
    RenameDir { old: String, name: String },
    DeleteFile { name: String },
    DeleteDir { path: String, file_count: usize },
}

struct App {
    folder: Option<PathBuf>,
    tree: Dir,
    files: Vec<String>,
    dirs: Vec<String>,
    map: MapData,
    view: MapView,

    open_file: Option<String>,
    text: String,
    dirty: bool,
    last_edit: Instant,
    editor: EditorState,

    tab: Tab,
    show_sidebar: bool,
    show_settings: bool,
    settings: Settings,

    search_query: String,
    search_focus: bool,
    search_cache_key: String,
    search_hits: Vec<SearchHit>,

    dialog: Dialog,
    dialog_error: String,
    dialog_focus: bool,
    status: String,

    /// Фоновые диалоги выбора папки / картинок (чтобы интерфейс не зависал).
    folder_picker: Option<Receiver<Option<PathBuf>>>,
    image_picker: Option<Receiver<Option<Vec<PathBuf>>>>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self {
            folder: None,
            tree: Dir::default(),
            files: Vec::new(),
            dirs: Vec::new(),
            map: MapData::default(),
            view: MapView::default(),
            open_file: None,
            text: String::new(),
            dirty: false,
            last_edit: Instant::now(),
            editor: EditorState::default(),
            tab: Tab::Editor,
            show_sidebar: true,
            show_settings: false,
            settings: Settings::default(),
            search_query: String::new(),
            search_focus: false,
            search_cache_key: String::new(),
            search_hits: Vec::new(),
            dialog: Dialog::None,
            dialog_error: String::new(),
            dialog_focus: false,
            status: String::new(),
            folder_picker: None,
            image_picker: None,
        };
        if let Some(st) = cc.storage {
            if let Some(s) = st.get_string("settings")
                && let Ok(parsed) = serde_json::from_str::<Settings>(&s)
            {
                app.settings = parsed;
            }
            if let Some(v) = st.get_string("show_sidebar") {
                app.show_sidebar = v == "1";
            }
            if let Some(folder) = st.get_string("last_folder") {
                let p = PathBuf::from(folder);
                if p.is_dir() {
                    app.load_folder(p);
                    if let Some(f) = st.get_string("last_file")
                        && app.files.contains(&f)
                    {
                        app.open(&f);
                    }
                }
            }
        }
        settings::apply(&cc.egui_ctx, &app.settings);
        app
    }

    // ---------- работа с файлами и папками ----------

    fn load_folder(&mut self, folder: PathBuf) {
        self.save_current();
        self.open_file = None;
        self.text.clear();
        self.dirty = false;
        self.editor.clear_cache();
        self.map = storage::load_map(&folder);
        self.folder = Some(folder);
        self.view = MapView::default();
        self.search_query.clear();
        self.invalidate_search();
        self.refresh();
    }

    fn invalidate_search(&mut self) {
        self.search_cache_key.clear();
        self.search_hits.clear();
    }

    fn refresh(&mut self) {
        let Some(folder) = &self.folder else { return };
        self.tree = storage::scan(folder);
        self.files.clear();
        self.dirs.clear();
        self.tree.all_files(&mut self.files);
        self.tree.all_dirs(&mut self.dirs);
        if self.map.sync_with_files(&self.files) {
            self.save_map();
        }
        if let Some(f) = &self.open_file
            && !self.files.contains(f)
        {
            self.open_file = None;
            self.text.clear();
            self.dirty = false;
        }
        self.invalidate_search();
    }

    fn save_map(&mut self) {
        if let Some(folder) = &self.folder
            && let Err(e) = storage::save_map(folder, &self.map)
        {
            self.status = self.settings.lang.err_save_map(e);
        }
    }

    fn open_dialog(&mut self, dialog: Dialog) {
        self.dialog = dialog;
        self.dialog_error.clear();
        self.dialog_focus = true;
    }

    fn save_current(&mut self) {
        if !self.dirty {
            return;
        }
        if let (Some(folder), Some(name)) = (&self.folder, &self.open_file) {
            let lang = self.settings.lang;
            match storage::write_atomic(&storage::abs(folder, name), self.text.as_bytes()) {
                Ok(()) => {
                    self.dirty = false;
                    self.status = lang.saved(storage::display_name(name));
                }
                Err(e) => self.status = lang.err_save(e),
            }
        }
    }

    fn open(&mut self, rel: &str) {
        if self.open_file.as_deref() == Some(rel) {
            self.tab = Tab::Editor;
            return;
        }
        self.save_current();
        let Some(folder) = &self.folder else { return };
        match storage::read_text(&storage::abs(folder, rel)) {
            Ok(t) => {
                self.text = t;
                self.open_file = Some(rel.to_string());
                self.dirty = false;
                self.editor.reset_file();
                self.tab = Tab::Editor;
            }
            Err(e) => self.status = self.settings.lang.err_open_file(e),
        }
    }

    fn create_file(&mut self, dir: &str, name: &str, pos: Option<[f32; 2]>) -> Result<(), String> {
        let lang = self.settings.lang;
        let t = lang.tr();
        let folder = self.folder.clone().ok_or(t.err_folder_not_selected)?;
        let fname = storage::file_name_from_input(name, lang)?;
        let rel = storage::join(dir, &fname);
        let path = storage::abs(&folder, &rel);
        if path.exists() {
            return Err(t.err_file_exists.into());
        }
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, "").map_err(|e| e.to_string())?;
        if let Some(p) = pos {
            self.map.nodes.insert(rel.clone(), p);
        }
        self.refresh();
        self.save_map();
        self.open(&rel);
        Ok(())
    }

    fn create_dir(&mut self, parent: &str, name: &str) -> Result<(), String> {
        let lang = self.settings.lang;
        let t = lang.tr();
        let folder = self.folder.clone().ok_or(t.err_folder_not_selected)?;
        let dname = storage::dir_name_from_input(name, lang)?;
        let rel = storage::join(parent, &dname);
        let path = storage::abs(&folder, &rel);
        if path.exists() {
            return Err(t.err_folder_exists.into());
        }
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        self.refresh();
        Ok(())
    }

    fn rename_file(&mut self, old: &str, name: &str) -> Result<(), String> {
        let lang = self.settings.lang;
        let t = lang.tr();
        let folder = self.folder.clone().ok_or(t.err_folder_not_selected)?;
        let fname = storage::file_name_from_input(name, lang)?;
        let new = storage::join(storage::parent(old), &fname);
        if new == old {
            return Ok(());
        }
        let old_abs = storage::abs(&folder, old);
        let new_abs = storage::abs(&folder, &new);
        if new_abs.exists() && !storage::is_same_disk_entry(&old_abs, &new_abs) {
            return Err(t.err_file_exists.into());
        }
        if self.open_file.as_deref() == Some(old) {
            self.save_current();
        }
        std::fs::rename(&old_abs, &new_abs).map_err(|e| e.to_string())?;
        self.map.rename(old, &new);
        if self.open_file.as_deref() == Some(old) {
            self.open_file = Some(new);
        }
        self.save_map();
        self.refresh();
        Ok(())
    }

    fn rename_dir(&mut self, old_dir: &str, name: &str) -> Result<(), String> {
        let lang = self.settings.lang;
        let t = lang.tr();
        let folder = self.folder.clone().ok_or(t.err_folder_not_selected)?;
        let dname = storage::dir_name_from_input(name, lang)?;
        let new_dir = storage::join(storage::parent(old_dir), &dname);
        if new_dir == old_dir {
            return Ok(());
        }
        let old_abs = storage::abs(&folder, old_dir);
        let new_abs = storage::abs(&folder, &new_dir);
        if new_abs.exists() && !storage::is_same_disk_entry(&old_abs, &new_abs) {
            return Err(t.err_folder_exists.into());
        }
        self.save_current();
        std::fs::rename(&old_abs, &new_abs).map_err(|e| e.to_string())?;
        self.map.rename_dir(old_dir, &new_dir);
        let pre = format!("{old_dir}/");
        if let Some(open) = &mut self.open_file
            && let Some(rest) = open.strip_prefix(&pre)
        {
            *open = format!("{new_dir}/{rest}");
        }
        self.save_map();
        self.refresh();
        Ok(())
    }

    fn move_file(&mut self, old: &str, target_dir: &str) -> Result<(), String> {
        let t = self.settings.lang.tr();
        let folder = self.folder.clone().ok_or(t.err_folder_not_selected)?;
        let new = storage::join(target_dir, storage::base_name(old));
        if new == old {
            return Ok(());
        }
        if storage::abs(&folder, &new).exists() {
            return Err(t.err_target_file_exists.into());
        }
        if self.open_file.as_deref() == Some(old) {
            self.save_current();
        }
        std::fs::rename(storage::abs(&folder, old), storage::abs(&folder, &new))
            .map_err(|e| e.to_string())?;
        self.map.rename(old, &new);
        if self.open_file.as_deref() == Some(old) {
            self.open_file = Some(new);
        }
        self.save_map();
        self.refresh();
        Ok(())
    }

    fn move_dir(&mut self, old_dir: &str, target_dir: &str) -> Result<(), String> {
        let t = self.settings.lang.tr();
        let folder = self.folder.clone().ok_or(t.err_folder_not_selected)?;
        if target_dir == old_dir || target_dir.starts_with(&format!("{old_dir}/")) {
            return Err(t.err_move_into_self.into());
        }
        let new_dir = storage::join(target_dir, storage::base_name(old_dir));
        if new_dir == old_dir {
            return Ok(());
        }
        if storage::abs(&folder, &new_dir).exists() {
            return Err(t.err_target_folder_exists.into());
        }
        self.save_current();
        std::fs::rename(storage::abs(&folder, old_dir), storage::abs(&folder, &new_dir))
            .map_err(|e| e.to_string())?;
        self.map.rename_dir(old_dir, &new_dir);
        let pre = format!("{old_dir}/");
        if let Some(open) = &mut self.open_file
            && let Some(rest) = open.strip_prefix(&pre)
        {
            *open = format!("{new_dir}/{rest}");
        }
        self.save_map();
        self.refresh();
        Ok(())
    }

    fn delete_file(&mut self, rel: &str) {
        let Some(folder) = self.folder.clone() else { return };
        let lang = self.settings.lang;
        let path = storage::abs(&folder, rel);
        if rel.is_empty() || path == folder {
            self.status = lang.tr().err_invalid_delete_path.into();
            return;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => {
                if self.open_file.as_deref() == Some(rel) {
                    self.open_file = None;
                    self.text.clear();
                    self.dirty = false;
                }
            }
            Err(e) => self.status = lang.err_delete(e),
        }
        self.refresh();
    }

    fn delete_dir(&mut self, rel: &str, only_if_empty: bool) {
        let Some(folder) = self.folder.clone() else { return };
        let lang = self.settings.lang;
        let path = storage::abs(&folder, rel);
        if rel.is_empty() || path == folder {
            self.status = lang.tr().err_invalid_delete_path.into();
            return;
        }
        let res = if only_if_empty {
            std::fs::remove_dir(&path)
        } else {
            std::fs::remove_dir_all(&path)
        };
        match res {
            Ok(()) => {
                let pre = format!("{rel}/");
                if self.open_file.as_deref().is_some_and(|f| f.starts_with(&pre)) {
                    self.open_file = None;
                    self.text.clear();
                    self.dirty = false;
                }
            }
            Err(e) => self.status = lang.err_delete_dir(e),
        }
        self.refresh();
    }

    fn request_delete_dir(&mut self, rel: String) {
        let Some(folder) = &self.folder else { return };
        let lang = self.settings.lang;
        let abs = storage::abs(folder, &rel);
        if rel.is_empty() || abs == *folder {
            self.status = lang.tr().err_invalid_delete_path.into();
            return;
        }
        match storage::count_disk_entries(&abs) {
            Ok(0) => self.delete_dir(&rel, true),
            Ok(count) => self.open_dialog(Dialog::DeleteDir { path: rel, file_count: count }),
            Err(e) => self.status = lang.err_check_dir(e),
        }
    }

    fn apply_tree_action(&mut self, act: TreeAction) {
        match act {
            TreeAction::Open(f) => self.open(&f),
            TreeAction::OpenAtLine(f, line) => {
                self.open(&f);
                self.editor.scroll_to_line = Some(line);
            }
            TreeAction::FocusOnMap(f) => {
                self.tab = Tab::Map;
                self.view.focus_on = Some(f);
            }
            TreeAction::NewFile(dir) => {
                self.open_dialog(Dialog::NewFile { dir, name: String::new(), pos: None });
            }
            TreeAction::NewDir(parent) => {
                self.open_dialog(Dialog::NewDir { parent, name: String::new() });
            }
            TreeAction::RenameFile(f) => {
                let name = storage::display_name(&f).to_string();
                self.open_dialog(Dialog::RenameFile { old: f, name });
            }
            TreeAction::RenameDir(d) => {
                let name = storage::base_name(&d).to_string();
                self.open_dialog(Dialog::RenameDir { old: d, name });
            }
            TreeAction::DeleteFile(f) => {
                self.open_dialog(Dialog::DeleteFile { name: f });
            }
            TreeAction::DeleteDir(d) => self.request_delete_dir(d),
            TreeAction::MoveFile { file, target_dir } => {
                if let Err(e) = self.move_file(&file, &target_dir) {
                    self.status = e;
                }
            }
            TreeAction::MoveDir { dir, target_dir } => {
                if let Err(e) = self.move_dir(&dir, &target_dir) {
                    self.status = e;
                }
            }
        }
    }

    // ---------- фоновые диалоги ----------

    fn pick_folder(&mut self, ctx: &egui::Context) {
        if self.folder_picker.is_some() {
            return;
        }
        let title = self.settings.lang.tr().pick_folder_title;
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = rfd::FileDialog::new()
                .set_title(title)
                .pick_folder();
            let _ = tx.send(res);
            ctx.request_repaint();
        });
        self.folder_picker = Some(rx);
    }

    fn poll_folder_picker(&mut self) {
        let Some(rx) = &self.folder_picker else { return };
        match rx.try_recv() {
            Ok(res) => {
                self.folder_picker = None;
                if let Some(p) = res {
                    self.load_folder(p);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.folder_picker = None,
        }
    }

    fn pick_images(&mut self, ctx: &egui::Context) {
        if self.image_picker.is_some() {
            return;
        }
        let t = self.settings.lang.tr();
        let title = t.pick_image_title;
        let filter = t.images_filter_name;
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = rfd::FileDialog::new()
                .set_title(title)
                .add_filter(filter, &storage::IMAGE_EXTS)
                .pick_files();
            let _ = tx.send(res);
            ctx.request_repaint();
        });
        self.image_picker = Some(rx);
    }

    fn poll_image_picker(&mut self) {
        let Some(rx) = &self.image_picker else { return };
        match rx.try_recv() {
            Ok(res) => {
                self.image_picker = None;
                if let Some(paths) = res {
                    self.insert_image_files(&paths);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.image_picker = None,
        }
    }

    fn insert_image_files(&mut self, paths: &[PathBuf]) {
        let Some(folder) = self.folder.clone() else { return };
        let lang = self.settings.lang;
        if self.open_file.is_none() {
            self.status = lang.tr().open_file_for_image_first.into();
            return;
        }
        let mut added = 0;
        for p in paths {
            if !storage::is_image(p) {
                continue;
            }
            match storage::import_image(&folder, p) {
                Ok(rel) => {
                    self.editor.insert_image_link(&mut self.text, &rel);
                    added += 1;
                }
                Err(e) => self.status = lang.err_insert_image(e),
            }
        }
        if added > 0 {
            self.dirty = true;
            self.last_edit = Instant::now();
            self.tab = Tab::Editor;
            self.invalidate_search();
        }
    }

    // ---------- интерфейс ----------

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.settings.lang.tr();
        ui.horizontal(|ui| {
            let icon = if self.show_sidebar { t.files_hide } else { t.files_show };
            if ui
                .selectable_label(self.show_sidebar, icon)
                .on_hover_text(t.toggle_files_tip)
                .clicked()
            {
                self.show_sidebar = !self.show_sidebar;
            }
            ui.separator();
            let picking = self.folder_picker.is_some();
            if ui
                .add_enabled(!picking, egui::Button::new(t.open_folder_btn))
                .clicked()
            {
                self.pick_folder(&ui.ctx().clone());
            }
            ui.separator();
            ui.selectable_value(&mut self.tab, Tab::Editor, t.tab_editor);
            ui.selectable_value(&mut self.tab, Tab::Map, t.tab_map);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .selectable_label(self.show_settings, "⚙")
                    .on_hover_text(t.settings_tip)
                    .clicked()
                {
                    self.show_settings = !self.show_settings;
                }
                if let Some(folder) = &self.folder {
                    ui.weak(folder.display().to_string());
                }
            });
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let lang = self.settings.lang;
        let t = lang.tr();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.strong(t.files_header);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.folder.is_some() {
                    if ui.small_button("🔄").on_hover_text(t.refresh_tip).clicked() {
                        self.refresh();
                        self.editor.clear_cache();
                    }
                    if ui.small_button("📁").on_hover_text(t.new_folder_tip).clicked() {
                        self.open_dialog(Dialog::NewDir { parent: String::new(), name: String::new() });
                    }
                    if ui.small_button("➕").on_hover_text(t.new_file_tip).clicked() {
                        self.open_dialog(Dialog::NewFile { dir: String::new(), name: String::new(), pos: None });
                    }
                }
            });
        });

        if self.folder.is_none() {
            ui.separator();
            ui.label(t.folder_not_selected_dot);
            let picking = self.folder_picker.is_some();
            if ui
                .add_enabled(!picking, egui::Button::new(t.open_folder_btn))
                .clicked()
            {
                self.pick_folder(&ui.ctx().clone());
            }
            return;
        }

        // Строка поиска: `текст` — по имени, `#текст` — внутри файлов
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_text = !self.search_query.is_empty();
                if has_text && ui.small_button("×").on_hover_text(t.clear_search_tip).clicked() {
                    self.search_query.clear();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .desired_width(ui.available_width())
                            .clip_text(true)
                            .hint_text(t.search_hint),
                    );
                    if self.search_focus {
                        resp.request_focus();
                        self.search_focus = false;
                    }
                    if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.search_query.clear();
                        resp.surrender_focus();
                    }
                });
            });
        });
        ui.separator();

        let mut action: Option<TreeAction> = None;

        // Зона сброса «В корень» при перетаскивании из подпапки
        if let Some(dragged) = egui::DragAndDrop::payload::<DragItem>(ui.ctx())
            && dragged.can_move_to("")
        {
            let (r, dropped) = ui.dnd_drop_zone::<DragItem, _>(
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .corner_radius(CornerRadius::same(4))
                    .stroke(Stroke::new(1.0, pal.accent)),
                |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(t.drop_to_root);
                },
            );
            let _ = r;
            if let Some(item) = dropped {
                match item.as_ref() {
                    DragItem::File(f) => {
                        action = Some(TreeAction::MoveFile { file: f.clone(), target_dir: String::new() });
                    }
                    DragItem::Dir(d) => {
                        action = Some(TreeAction::MoveDir { dir: d.clone(), target_dir: String::new() });
                    }
                }
            }
            ui.add_space(4.0);
        }

        let query = self.search_query.clone();
        match search::parse(&query) {
            SearchMode::None => {
                if self.tree.dirs.is_empty() && self.tree.files.is_empty() {
                    ui.weak(t.empty_folder_prompt);
                }
                let tree = self.tree.clone();
                let dirs = self.dirs.clone();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.render_dir(ui, &tree, &dirs, pal, &mut action);
                    });
            }
            SearchMode::ByName(q) => {
                let matched: Vec<String> = self
                    .files
                    .iter()
                    .filter(|f| search::contains_ci(storage::display_name(f), q) || search::contains_ci(f, q))
                    .cloned()
                    .collect();
                if matched.is_empty() {
                    ui.weak(t.nothing_found);
                } else {
                    let dirs = self.dirs.clone();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for f in &matched {
                                self.render_file_row(ui, f, true, &dirs, &mut action);
                            }
                        });
                }
            }
            SearchMode::InContent(q) => {
                if self.search_cache_key != q
                    && let Some(folder) = &self.folder
                {
                    self.search_hits = search::search_content(
                        folder,
                        &self.files,
                        self.open_file.as_deref(),
                        &self.text,
                        q,
                    );
                    self.search_cache_key = q.to_string();
                }
                if self.search_hits.is_empty() {
                    ui.weak(t.nothing_found_in_text);
                } else {
                    ui.weak(lang.found_count(self.search_hits.len()));
                    ui.add_space(2.0);
                    let hit_font_size = (self.settings.ui_size() * 0.9).max(10.0);
                    let hit_h = (hit_font_size * 2.7).round().max(34.0);
                    let hits = self.search_hits.clone();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for hit in &hits {
                            let dir = storage::parent(&hit.file);
                            let title = if dir.is_empty() {
                                storage::display_name(&hit.file).to_string()
                            } else {
                                format!("{}  ({dir})", storage::display_name(&hit.file))
                            };
                            let resp = ui
                                .scope(|ui| {
                                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(format!("{title}\n{}", hit.snippet))
                                            .size(hit_font_size),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Truncate);
                                    ui.add_sized([ui.available_width(), hit_h], btn)
                                })
                                .inner;
                            if resp.clicked() {
                                action = Some(TreeAction::OpenAtLine(hit.file.clone(), hit.line_no));
                            }
                            ui.add_space(2.0);
                        }
                    });
                }
            }
        }

        // Плавающая подпись при перетаскивании файла/папки
        if let (Some(item), Some(pos)) = (
            egui::DragAndDrop::payload::<DragItem>(ui.ctx()),
            ui.ctx().pointer_latest_pos(),
        ) {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("dnd_preview"),
            ));
            let text = item.label();
            let dnd_font = self.settings.font_id((self.settings.ui_size() * 0.93).max(11.0));
            let galley = painter.layout_no_wrap(text, dnd_font, pal.text);
            let rect = egui::Rect::from_min_size(pos + vec2(14.0, 14.0), galley.size() + vec2(12.0, 8.0));
            painter.rect_filled(rect, CornerRadius::same(4), pal.panel);
            painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
            painter.galley(rect.min + vec2(6.0, 4.0), galley, pal.text);
        }

        if let Some(act) = action {
            self.apply_tree_action(act);
        }
    }

    fn render_dir(
        &self,
        ui: &mut egui::Ui,
        dir: &Dir,
        all_dirs: &[String],
        pal: &Palette,
        action: &mut Option<TreeAction>,
    ) {
        let t = self.settings.lang.tr();
        let row_h = (self.settings.ui_size() * 1.55).round().max(22.0);
        for sub in &dir.dirs {
            let id = ui.scope_id().with(("dir_node", &sub.path));
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                true,
            );
            let open = state.is_open();
            let icon = if open { "📂" } else { "📁" };
            let label = format!("{icon} {}", storage::base_name(&sub.path));
            let resp = ui.add_sized(
                [ui.available_width(), row_h],
                egui::Button::selectable(false, label)
                    .truncate()
                    .sense(Sense::click_and_drag()),
            );
            if resp.clicked() {
                state.toggle(ui);
            }
            if resp.drag_started() {
                resp.dnd_set_drag_payload(DragItem::Dir(sub.path.clone()));
            }
            if let Some(item) = resp.dnd_hover_payload::<DragItem>()
                && item.can_move_to(&sub.path)
            {
                ui.painter().rect_stroke(
                    resp.rect,
                    CornerRadius::same(4),
                    Stroke::new(1.5, pal.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(item) = resp.dnd_release_payload::<DragItem>()
                && item.can_move_to(&sub.path)
            {
                match item.as_ref() {
                    DragItem::File(f) => {
                        *action = Some(TreeAction::MoveFile {
                            file: f.clone(),
                            target_dir: sub.path.clone(),
                        });
                    }
                    DragItem::Dir(d) => {
                        *action = Some(TreeAction::MoveDir {
                            dir: d.clone(),
                            target_dir: sub.path.clone(),
                        });
                    }
                }
            }
            resp.context_menu(|ui| {
                if ui.button(t.menu_new_file).clicked() {
                    *action = Some(TreeAction::NewFile(sub.path.clone()));
                    ui.close();
                }
                if ui.button(t.menu_new_subfolder).clicked() {
                    *action = Some(TreeAction::NewDir(sub.path.clone()));
                    ui.close();
                }
                ui.separator();
                if ui.button(t.menu_rename).clicked() {
                    *action = Some(TreeAction::RenameDir(sub.path.clone()));
                    ui.close();
                }
                ui.menu_button(t.menu_move_to, |ui| {
                    let item = DragItem::Dir(sub.path.clone());
                    if ui.add_enabled(item.can_move_to(""), egui::Button::new(t.menu_root)).clicked() {
                        *action = Some(TreeAction::MoveDir {
                            dir: sub.path.clone(),
                            target_dir: String::new(),
                        });
                        ui.close();
                    }
                    for d in all_dirs {
                        if ui.add_enabled(item.can_move_to(d), egui::Button::new(format!("📁 {d}"))).clicked() {
                            *action = Some(TreeAction::MoveDir {
                                dir: sub.path.clone(),
                                target_dir: d.clone(),
                            });
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if ui.button(t.menu_delete_folder).clicked() {
                    *action = Some(TreeAction::DeleteDir(sub.path.clone()));
                    ui.close();
                }
            });

            state.show_body_indented(&resp, ui, |ui| {
                self.render_dir(ui, sub, all_dirs, pal, action);
            });
        }

        for f in &dir.files {
            self.render_file_row(ui, f, false, all_dirs, action);
        }
    }

    fn render_file_row(
        &self,
        ui: &mut egui::Ui,
        f: &str,
        show_folder: bool,
        all_dirs: &[String],
        action: &mut Option<TreeAction>,
    ) {
        let selected = self.open_file.as_deref() == Some(f);
        let mut label = storage::display_name(f).to_string();
        if selected && self.dirty {
            label.push_str(" •");
        }
        if show_folder {
            let dir = storage::parent(f);
            if !dir.is_empty() {
                label.push_str(&format!("  ({dir})"));
            }
        }
        let row_h = (self.settings.ui_size() * 1.55).round().max(22.0);
        let resp = ui.add_sized(
            [ui.available_width(), row_h],
            egui::Button::selectable(selected, label)
                .truncate()
                .sense(Sense::click_and_drag()),
        );
        if resp.clicked() {
            *action = Some(TreeAction::Open(f.to_string()));
        }
        if resp.drag_started() {
            resp.dnd_set_drag_payload(DragItem::File(f.to_string()));
        }
        let t = self.settings.lang.tr();
        resp.context_menu(|ui| {
            if ui.button(t.menu_open).clicked() {
                *action = Some(TreeAction::Open(f.to_string()));
                ui.close();
            }
            if ui.button(t.menu_show_on_map).clicked() {
                *action = Some(TreeAction::FocusOnMap(f.to_string()));
                ui.close();
            }
            if ui.button(t.menu_rename).clicked() {
                *action = Some(TreeAction::RenameFile(f.to_string()));
                ui.close();
            }
            if !all_dirs.is_empty() || !storage::parent(f).is_empty() {
                ui.menu_button(t.menu_move_to, |ui| {
                    let cur = storage::parent(f);
                    if ui.add_enabled(!cur.is_empty(), egui::Button::new(t.menu_root)).clicked() {
                        *action = Some(TreeAction::MoveFile {
                            file: f.to_string(),
                            target_dir: String::new(),
                        });
                        ui.close();
                    }
                    for d in all_dirs {
                        if ui.add_enabled(cur != d, egui::Button::new(format!("📁 {d}"))).clicked() {
                            *action = Some(TreeAction::MoveFile {
                                file: f.to_string(),
                                target_dir: d.clone(),
                            });
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            if ui.button(t.menu_delete).clicked() {
                *action = Some(TreeAction::DeleteFile(f.to_string()));
                ui.close();
            }
        });
    }

    fn editor_panel(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let t = self.settings.lang.tr();
        let Some(name) = self.open_file.clone() else {
            ui.centered_and_justified(|ui| {
                if self.folder.is_none() {
                    ui.label(t.open_folder_to_start);
                } else {
                    ui.label(t.select_file_prompt);
                }
            });
            return;
        };
        let Some(folder) = self.folder.clone() else { return };

        ui.horizontal(|ui| {
            ui.heading(storage::display_name(&name));
            let dir = storage::parent(&name);
            if !dir.is_empty() {
                ui.weak(format!("📁 {dir}"));
            }
            if self.dirty {
                ui.weak(t.unsaved_badge);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let picking = self.image_picker.is_some();
                if ui
                    .add_enabled(!picking, egui::Button::new(t.image_btn))
                    .on_hover_text(t.image_btn_tip)
                    .clicked()
                {
                    self.pick_images(&ui.ctx().clone());
                }
            });
        });
        ui.separator();

        let highlight = match search::parse(&self.search_query) {
            SearchMode::InContent(q) => Some(q.to_string()),
            _ => None,
        };

        let changed = editor::show(
            ui,
            &folder,
            &name,
            &mut self.text,
            &mut self.editor,
            &self.settings,
            pal,
            highlight.as_deref(),
        );
        if changed {
            self.dirty = true;
            self.last_edit = Instant::now();
            if let Some(q) = &highlight
                && self.search_cache_key == *q
            {
                search::update_file_hits(&mut self.search_hits, &name, &self.text, q);
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        type DialogAction = Box<dyn FnOnce(&mut App) -> Result<(), String>>;
        let mut close = false;
        let mut action: Option<DialogAction> = None;
        let focus = std::mem::take(&mut self.dialog_focus);
        let err_msg = self.dialog_error.clone();
        let lang = self.settings.lang;
        let t = lang.tr();

        match &mut self.dialog {
            Dialog::None => return,
            Dialog::NewFile { dir, name, pos } => {
                egui::Modal::new(egui::Id::unique("dlg_new")).show(ctx, |ui| {
                    ui.heading(t.dlg_new_file);
                    if !dir.is_empty() {
                        ui.weak(lang.in_folder(dir));
                    }
                    let r = ui.text_edit_singleline(name);
                    if focus {
                        r.request_focus();
                    }
                    if !err_msg.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &err_msg);
                    }
                    ui.horizontal(|ui| {
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if ui.button(t.btn_create).clicked() || enter {
                            let (d, n, p) = (dir.clone(), name.clone(), *pos);
                            action = Some(Box::new(move |a| a.create_file(&d, &n, p)));
                        }
                        if ui.button(t.btn_cancel).clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::NewDir { parent, name } => {
                egui::Modal::new(egui::Id::unique("dlg_new_dir")).show(ctx, |ui| {
                    ui.heading(t.dlg_new_folder);
                    if !parent.is_empty() {
                        ui.weak(lang.inside_folder(parent));
                    }
                    let r = ui.text_edit_singleline(name);
                    if focus {
                        r.request_focus();
                    }
                    if !err_msg.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &err_msg);
                    }
                    ui.horizontal(|ui| {
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if ui.button(t.btn_create).clicked() || enter {
                            let (p, n) = (parent.clone(), name.clone());
                            action = Some(Box::new(move |a| a.create_dir(&p, &n)));
                        }
                        if ui.button(t.btn_cancel).clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::RenameFile { old, name } => {
                egui::Modal::new(egui::Id::unique("dlg_rename")).show(ctx, |ui| {
                    ui.heading(t.dlg_rename_file);
                    let r = ui.text_edit_singleline(name);
                    if focus {
                        r.request_focus();
                    }
                    if !err_msg.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &err_msg);
                    }
                    ui.horizontal(|ui| {
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if ui.button(t.btn_done).clicked() || enter {
                            let (o, n) = (old.clone(), name.clone());
                            action = Some(Box::new(move |a| a.rename_file(&o, &n)));
                        }
                        if ui.button(t.btn_cancel).clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::RenameDir { old, name } => {
                egui::Modal::new(egui::Id::unique("dlg_rename_dir")).show(ctx, |ui| {
                    ui.heading(t.dlg_rename_folder);
                    let r = ui.text_edit_singleline(name);
                    if focus {
                        r.request_focus();
                    }
                    if !err_msg.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &err_msg);
                    }
                    ui.horizontal(|ui| {
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if ui.button(t.btn_done).clicked() || enter {
                            let (o, n) = (old.clone(), name.clone());
                            action = Some(Box::new(move |a| a.rename_dir(&o, &n)));
                        }
                        if ui.button(t.btn_cancel).clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::DeleteFile { name } => {
                egui::Modal::new(egui::Id::unique("dlg_delete")).show(ctx, |ui| {
                    ui.heading(t.dlg_delete_file);
                    ui.label(lang.confirm_delete_file(storage::display_name(name)));
                    ui.horizontal(|ui| {
                        if ui.button(t.btn_delete).clicked() {
                            let n = name.clone();
                            action = Some(Box::new(move |a| {
                                a.delete_file(&n);
                                Ok(())
                            }));
                        }
                        if ui.button(t.btn_cancel).clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::DeleteDir { path, file_count } => {
                egui::Modal::new(egui::Id::unique("dlg_delete_dir")).show(ctx, |ui| {
                    ui.heading(t.dlg_delete_folder);
                    ui.label(lang.confirm_delete_dir(storage::base_name(path), *file_count));
                    ui.horizontal(|ui| {
                        if ui.button(t.btn_delete_all).clicked() {
                            let p = path.clone();
                            action = Some(Box::new(move |a| {
                                a.delete_dir(&p, false);
                                Ok(())
                            }));
                        }
                        if ui.button(t.btn_cancel).clicked() {
                            close = true;
                        }
                    });
                });
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }
        if let Some(act) = action {
            match act(self) {
                Ok(()) => close = true,
                Err(e) => {
                    self.dialog_error = e.clone();
                    self.status = e;
                    self.dialog_focus = true;
                }
            }
        }
        if close {
            self.dialog = Dialog::None;
            self.dialog_error.clear();
            self.dialog_focus = false;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_folder_picker();
        self.poll_image_picker();

        // горячие клавиши (не срабатывают поверх модальных диалогов)
        let no_dialog = matches!(self.dialog, Dialog::None);
        if no_dialog {
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S))) {
                self.save_current();
            }
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::B))) {
                self.show_sidebar = !self.show_sidebar;
            }
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::M))) {
                self.tab = if self.tab == Tab::Map { Tab::Editor } else { Tab::Map };
            }
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::F))) {
                self.show_sidebar = true;
                self.search_focus = true;
            }
        }

        // Вставка картинки из буфера обмена (Ctrl+V)
        if self.tab == Tab::Editor
            && self.open_file.is_some()
            && no_dialog
            && !self.show_settings
            && let Some(img) = editor::take_pasted_image(&ctx)
            && let Some(folder) = self.folder.clone()
        {
            let lang = self.settings.lang;
            match storage::save_pasted_image(&folder, &img, lang) {
                Ok(rel) => {
                    self.editor.insert_image_link(&mut self.text, &rel);
                    self.dirty = true;
                    self.last_edit = Instant::now();
                    self.invalidate_search();
                    self.status = lang.tr().image_pasted.into();
                }
                Err(e) => self.status = lang.err_insert_image(e),
            }
        }

        // Перетаскивание картинок в окно
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.insert_image_files(&dropped);
        }

        // автосохранение через небольшую паузу после последнего ввода
        if self.dirty {
            let left = AUTOSAVE_DELAY.saturating_sub(self.last_edit.elapsed());
            if left.is_zero() {
                self.save_current();
            } else {
                ctx.request_repaint_after(left);
            }
        }

        let pal = settings::palette(self.settings.theme);

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(3.0);
            self.top_bar(ui);
            ui.add_space(3.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            let t = self.settings.lang.tr();
            ui.horizontal(|ui| {
                ui.weak(&self.status);
                if self.settings.show_hints {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(t.status_hotkeys_hint);
                    });
                }
            });
        });
        if self.show_sidebar {
            egui::Panel::left("files")
                .resizable(true)
                .default_size(240.0)
                .min_size(160.0)
                .max_size(520.0)
                .show(ui, |ui| self.sidebar(ui, &pal));
        }
        egui::CentralPanel::default_margins().show(ui, |ui| match self.tab {
            Tab::Editor => self.editor_panel(ui, &pal),
            Tab::Map => {
                if self.folder.is_none() {
                    let msg = self.settings.lang.tr().open_folder_for_map;
                    ui.centered_and_justified(|ui| {
                        ui.label(msg);
                    });
                } else {
                    let out = map::show(
                        ui,
                        &mut self.map,
                        &mut self.view,
                        self.open_file.as_deref(),
                        &pal,
                        &self.settings,
                    );
                    if out.changed {
                        self.save_map();
                    }
                    if let Some(f) = out.open {
                        self.open(&f);
                    }
                    if let Some(f) = out.delete {
                        self.open_dialog(Dialog::DeleteFile { name: f });
                    }
                    if let Some(f) = out.rename {
                        let name = storage::display_name(&f).to_string();
                        self.open_dialog(Dialog::RenameFile { old: f, name });
                    }
                    if let Some(p) = out.new_file_at {
                        self.open_dialog(Dialog::NewFile {
                            dir: String::new(),
                            name: String::new(),
                            pos: Some(p),
                        });
                    }
                }
            }
        });

        // Подсказка поверх окна, когда пользователь тащит файл извне
        if self.open_file.is_some() && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let rect = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop_overlay"),
            ));
            painter.rect_filled(rect, 0.0, Color32::from_black_alpha(150));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.settings.lang.tr().drop_image_overlay,
                self.settings.font_id(self.settings.ui_size() * 1.4),
                Color32::WHITE,
            );
        }

        let prev_lang = self.settings.lang;
        if settings::window(&ctx, &mut self.show_settings, &mut self.settings) {
            if self.settings.lang != prev_lang {
                self.status.clear();
                self.dialog_error.clear();
            }
            settings::apply(&ctx, &self.settings);
        }

        self.dialogs(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_current();
        if let Ok(json) = serde_json::to_string(&self.settings) {
            storage.set_string("settings", json);
        }
        storage.set_string("show_sidebar", if self.show_sidebar { "1" } else { "0" }.into());
        if let Some(f) = &self.folder {
            storage.set_string("last_folder", f.display().to_string());
        }
        storage.set_string("last_file", self.open_file.clone().unwrap_or_default());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_current();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяем, что все значки есть во встроенных шрифтах (и в обычном, и в моноширинном).
    #[test]
    fn icons_have_glyphs() {
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(Default::default(), |_| {});
        for font in [egui::FontId::proportional(14.0), egui::FontId::monospace(14.0)] {
            let mut missing = Vec::new();
            for s in [
                "◀", "▶", "📂", "📁", "📝", "🗺", "⚙", "🔄", "➕", "🖼", "🔍", "🗑", "×", "📥",
                "•", "·", "—", "«", "»", "“", "”", "…",
            ] {
                if !ctx.fonts_mut(|f| f.has_glyphs(&font, s)) {
                    missing.push(s);
                }
            }
            assert!(missing.is_empty(), "нет глифов ({:?}) для: {missing:?}", font.family);
        }
    }

    #[test]
    fn settings_old_json_compat() {
        let old = r#"{"theme":"TokyoNight","font_size":18.0,"monospace":true,"show_map_hint":false}"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.font_size, 18.0);
        assert_eq!(s.ui_font_size, 14.0);
        assert!(s.monospace);
        assert!(!s.show_hints);
    }

    #[test]
    fn search_cyrillic_case_insensitive() {
        let r = search::find_ci_ranges("Привет, Мир! МИР", "мир");
        assert_eq!(r.len(), 2);
        assert_eq!(&"Привет, Мир! МИР"[r[0].0..r[0].1], "Мир");
        assert_eq!(&"Привет, Мир! МИР"[r[1].0..r[1].1], "МИР");
    }

    #[test]
    fn image_line_parsing() {
        assert_eq!(editor::parse_image_line("![](.images/a.png)"), Some(".images/a.png"));
        assert_eq!(editor::parse_image_line("  ![скрин](.images/b.jpg)  "), Some(".images/b.jpg"));
        assert_eq!(editor::parse_image_line("просто текст"), None);
    }

    #[test]
    fn insert_image_clean_newlines() {
        let mut st = EditorState::default();
        let mut text = "Строка 1".to_string();
        st.insert_image_link(&mut text, ".images/x.png");
        assert_eq!(text, "Строка 1\n![](.images/x.png)");
    }

    #[test]
    fn search_unicode_expansion_no_overlap() {
        // Турецкая 'İ' в нижнем регистре даёт два символа ('i' + U+0307) — диапазоны не должны пересекаться
        let s = "İİ test";
        let ranges = search::find_ci_ranges(s, "i");
        for w in ranges.windows(2) {
            assert!(w[0].1 <= w[1].0, "пересечение диапазонов: {ranges:?}");
        }
    }

    #[test]
    fn storage_abs_blocks_traversal() {
        let root = std::path::Path::new("/tmp/notes");
        let p = storage::abs(root, "../../etc/passwd");
        assert!(p.starts_with(root));
        assert_ne!(p, root);
        let p2 = storage::abs(root, "C:/Windows/win.ini");
        assert!(p2.starts_with(root));
        assert_ne!(p2, root);
        #[cfg(not(windows))]
        {
            // На Linux имена с двоеточием не должны схлопываться в корень папки
            let p3 = storage::abs(root, "Notes:old");
            assert_eq!(p3, root.join("Notes:old"));
        }
    }

    #[test]
    fn same_disk_entry_distinguishes_two_files() {
        let dir = std::env::temp_dir().join(format!("nm_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("one.txt");
        let b = dir.join("two.txt");
        std::fs::write(&a, "1").unwrap();
        std::fs::write(&b, "2").unwrap();
        assert!(storage::is_same_disk_entry(&a, &a));
        assert!(!storage::is_same_disk_entry(&a, &b));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_rejects_windows_reserved_and_trailing_dot() {
        use i18n::Lang;
        assert!(storage::file_name_from_input("CON", Lang::En).is_err());
        assert!(storage::file_name_from_input("nul.txt", Lang::Ru).is_err());
        assert!(storage::dir_name_from_input("folder.", Lang::En).is_err());
        assert!(storage::dir_name_from_input("bad\nname", Lang::Ru).is_err());
        assert_eq!(
            storage::file_name_from_input("Нормально", Lang::Ru).unwrap(),
            "Нормально.txt"
        );
    }

    #[test]
    fn locale_detection_parsing() {
        use i18n::{Lang, lang_from_locale_str};
        assert_eq!(lang_from_locale_str("ru_RU.UTF-8"), Some(Lang::Ru));
        assert_eq!(lang_from_locale_str("RU"), Some(Lang::Ru));
        assert_eq!(lang_from_locale_str("en_US.UTF-8"), Some(Lang::En));
        assert_eq!(lang_from_locale_str("de_DE.UTF-8"), Some(Lang::En));
        assert_eq!(lang_from_locale_str("C.UTF-8"), None);
        assert_eq!(lang_from_locale_str(""), None);
    }
}
