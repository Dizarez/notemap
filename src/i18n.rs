//! Локализация интерфейса: Русский и English.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Lang {
    Ru,
    En,
}

impl Default for Lang {
    fn default() -> Self {
        detect_system_lang()
    }
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::Ru, Lang::En];

    /// Название языка всегда на самом этом языке, чтобы его легко найти в списке.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Ru => "Русский",
            Lang::En => "English",
        }
    }

    pub fn tr(self) -> &'static Texts {
        match self {
            Lang::Ru => &RU,
            Lang::En => &EN,
        }
    }

    // ---- форматируемые строки ----

    pub fn saved(self, name: &str) -> String {
        match self {
            Lang::Ru => format!("Сохранено: {name}"),
            Lang::En => format!("Saved: {name}"),
        }
    }

    pub fn err_save_map(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Не удалось сохранить карту: {e}"),
            Lang::En => format!("Failed to save map: {e}"),
        }
    }

    pub fn err_save(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Ошибка сохранения: {e}"),
            Lang::En => format!("Save error: {e}"),
        }
    }

    pub fn err_open_file(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Не удалось открыть файл: {e}"),
            Lang::En => format!("Failed to open file: {e}"),
        }
    }

    pub fn err_delete(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Не удалось удалить: {e}"),
            Lang::En => format!("Failed to delete: {e}"),
        }
    }

    pub fn err_delete_dir(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Не удалось удалить папку: {e}"),
            Lang::En => format!("Failed to delete folder: {e}"),
        }
    }

    pub fn err_check_dir(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Не удалось проверить папку: {e}"),
            Lang::En => format!("Failed to check folder: {e}"),
        }
    }

    pub fn err_insert_image(self, e: impl std::fmt::Display) -> String {
        match self {
            Lang::Ru => format!("Не удалось вставить картинку: {e}"),
            Lang::En => format!("Failed to insert image: {e}"),
        }
    }

    pub fn err_load_image(self, rel: &str, err: &str) -> String {
        match self {
            Lang::Ru => format!("🖼 Не удалось загрузить {rel}: {err}"),
            Lang::En => format!("🖼 Failed to load {rel}: {err}"),
        }
    }

    pub fn image_hover(self, rel: &str) -> String {
        match self {
            Lang::Ru => format!("{rel} (ПКМ — меню, двойной клик — крупно)"),
            Lang::En => format!("{rel} (Right-click — menu, double-click — zoom)"),
        }
    }

    pub fn found_count(self, n: usize) -> String {
        match self {
            Lang::Ru => format!("Найдено: {n}"),
            Lang::En => format!("Found: {n}"),
        }
    }

    pub fn in_folder(self, dir: &str) -> String {
        match self {
            Lang::Ru => format!("В папке: {dir}"),
            Lang::En => format!("In folder: {dir}"),
        }
    }

    pub fn inside_folder(self, parent: &str) -> String {
        match self {
            Lang::Ru => format!("Внутри: {parent}"),
            Lang::En => format!("Inside: {parent}"),
        }
    }

    pub fn confirm_delete_file(self, name: &str) -> String {
        match self {
            Lang::Ru => format!("«{name}» будет удалён без возможности восстановления."),
            Lang::En => format!("“{name}” will be permanently deleted."),
        }
    }

    pub fn confirm_delete_dir(self, name: &str, count: usize) -> String {
        match self {
            Lang::Ru => format!(
                "Папка «{name}» не пустая (элементов внутри: {count}).\nУдалить её вместе со всем содержимым?"
            ),
            Lang::En => format!(
                "Folder “{name}” is not empty (items inside: {count}).\nDelete it along with all its contents?"
            ),
        }
    }
}

/// Разбирает строку локали окружения (`ru_RU.UTF-8`, `en_US.UTF-8`, `C.UTF-8` и т.п.).
pub fn lang_from_locale_str(s: &str) -> Option<Lang> {
    let t = s.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("C") || t.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    let low = t.to_ascii_lowercase();
    if low.starts_with("c.") {
        return None;
    }
    if low.starts_with("ru") || low.contains("russian") {
        Some(Lang::Ru)
    } else {
        Some(Lang::En)
    }
}

pub fn detect_system_lang() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && let Some(lang) = lang_from_locale_str(&val)
        {
            return lang;
        }
    }
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        // Primary language ID (младшие 10 бит): 0x19 == LANG_RUSSIAN
        if (lang_id & 0x03ff) == 0x19 {
            return Lang::Ru;
        }
    }
    Lang::En
}

pub struct Texts {
    // Верхняя панель
    pub files_hide: &'static str,
    pub files_show: &'static str,
    pub toggle_files_tip: &'static str,
    pub open_folder_btn: &'static str,
    pub tab_editor: &'static str,
    pub tab_map: &'static str,
    pub settings_tip: &'static str,

    // Боковая панель
    pub files_header: &'static str,
    pub refresh_tip: &'static str,
    pub new_folder_tip: &'static str,
    pub new_file_tip: &'static str,
    pub folder_not_selected_dot: &'static str,
    pub clear_search_tip: &'static str,
    pub search_hint: &'static str,
    pub drop_to_root: &'static str,
    pub empty_folder_prompt: &'static str,
    pub nothing_found: &'static str,
    pub nothing_found_in_text: &'static str,

    // Контекстные меню
    pub menu_new_file: &'static str,
    pub menu_new_subfolder: &'static str,
    pub menu_open: &'static str,
    pub menu_show_on_map: &'static str,
    pub menu_rename: &'static str,
    pub menu_move_to: &'static str,
    pub menu_root: &'static str,
    pub menu_delete: &'static str,
    pub menu_delete_file: &'static str,
    pub menu_delete_folder: &'static str,
    pub menu_delete_all_arrows: &'static str,
    pub menu_delete_arrow: &'static str,
    pub menu_new_file_here: &'static str,
    pub menu_reset_view: &'static str,

    // Редактор и картинки
    pub open_folder_to_start: &'static str,
    pub select_file_prompt: &'static str,
    pub unsaved_badge: &'static str,
    pub image_btn: &'static str,
    pub image_btn_tip: &'static str,
    pub editor_placeholder: &'static str,
    pub image_retry_tip: &'static str,
    pub menu_zoom_image: &'static str,
    pub menu_reload_image: &'static str,
    pub menu_remove_from_text: &'static str,
    pub close_btn: &'static str,
    pub drop_image_overlay: &'static str,
    pub image_pasted: &'static str,
    pub open_file_for_image_first: &'static str,

    // Карта и нижняя панель
    pub open_folder_for_map: &'static str,
    pub map_hint: &'static str,
    pub map_no_txt_files: &'static str,
    pub status_hotkeys_hint: &'static str,

    // Системные диалоги файлов
    pub pick_folder_title: &'static str,
    pub pick_image_title: &'static str,
    pub images_filter_name: &'static str,

    // Модальные диалоги
    pub dlg_new_file: &'static str,
    pub dlg_new_folder: &'static str,
    pub dlg_rename_file: &'static str,
    pub dlg_rename_folder: &'static str,
    pub dlg_delete_file: &'static str,
    pub dlg_delete_folder: &'static str,
    pub btn_create: &'static str,
    pub btn_done: &'static str,
    pub btn_delete: &'static str,
    pub btn_delete_all: &'static str,
    pub btn_cancel: &'static str,

    // Окно настроек
    pub settings_title: &'static str,
    pub settings_close_tip: &'static str,
    pub settings_lang: &'static str,
    pub settings_theme: &'static str,
    pub settings_font: &'static str,
    pub settings_font_regular: &'static str,
    pub settings_font_mono: &'static str,
    pub settings_text_size: &'static str,
    pub settings_ui_size: &'static str,
    pub settings_hints: &'static str,
    pub settings_show_hints: &'static str,
    pub settings_reset: &'static str,

    // Ошибки валидации и файловых операций
    pub err_folder_not_selected: &'static str,
    pub err_file_exists: &'static str,
    pub err_folder_exists: &'static str,
    pub err_target_file_exists: &'static str,
    pub err_target_folder_exists: &'static str,
    pub err_move_into_self: &'static str,
    pub err_invalid_delete_path: &'static str,
    pub err_empty_name: &'static str,
    pub err_invalid_chars: &'static str,
    pub err_windows_reserved: &'static str,
    pub err_corrupted_image: &'static str,
}

pub static RU: Texts = Texts {
    files_hide: "◀ Файлы",
    files_show: "▶ Файлы",
    toggle_files_tip: "Показать/скрыть список файлов (Ctrl+B)",
    open_folder_btn: "📂 Открыть папку",
    tab_editor: "📝 Редактор",
    tab_map: "🗺 Карта",
    settings_tip: "Настройки",

    files_header: "Файлы",
    refresh_tip: "Обновить список",
    new_folder_tip: "Новая папка",
    new_file_tip: "Новый файл",
    folder_not_selected_dot: "Папка не выбрана.",
    clear_search_tip: "Очистить поиск",
    search_hint: "🔍 файл или #текст",
    drop_to_root: "📥 В корень",
    empty_folder_prompt: "Здесь пока пусто. Нажми ➕ чтобы создать файл.",
    nothing_found: "Ничего не найдено",
    nothing_found_in_text: "В тексте ничего не найдено",

    menu_new_file: "➕ Новый файл",
    menu_new_subfolder: "📁 Новая подпапка",
    menu_open: "Открыть",
    menu_show_on_map: "Показать на карте",
    menu_rename: "Переименовать",
    menu_move_to: "Переместить в…",
    menu_root: "📁 Корень",
    menu_delete: "🗑 Удалить",
    menu_delete_file: "🗑 Удалить файл",
    menu_delete_folder: "🗑 Удалить папку",
    menu_delete_all_arrows: "Удалить все стрелки этого файла",
    menu_delete_arrow: "Удалить стрелку",
    menu_new_file_here: "➕ Новый файл здесь",
    menu_reset_view: "Сбросить вид",

    open_folder_to_start: "Открой папку с заметками, чтобы начать.",
    select_file_prompt: "Выбери файл слева или на карте.",
    unsaved_badge: "• не сохранено",
    image_btn: "🖼 Картинка",
    image_btn_tip: "Вставить картинку (или перетащи файл / Ctrl+V)",
    editor_placeholder: "Начни писать…",
    image_retry_tip: "Нажми, чтобы попробовать загрузить снова",
    menu_zoom_image: "🔍 Показать крупно",
    menu_reload_image: "🔄 Перезагрузить",
    menu_remove_from_text: "🗑 Удалить из текста",
    close_btn: "Закрыть",
    drop_image_overlay: "🖼 Отпусти картинку, чтобы вставить в заметку",
    image_pasted: "Картинка вставлена",
    open_file_for_image_first: "Сначала открой файл, куда вставить картинку",

    open_folder_for_map: "Открой папку, чтобы увидеть карту.",
    map_hint: "Клик — открыть · тяни карточку — переместить · тяни за точку справа — стрелка · ПКМ — меню (удалить, создать) · колесо — масштаб",
    map_no_txt_files: "В папке нет .txt файлов",
    status_hotkeys_hint: "Ctrl+S — сохранить · Ctrl+F — поиск · Ctrl+B — файлы · Ctrl+M — карта",

    pick_folder_title: "Выбери папку с заметками",
    pick_image_title: "Выбери картинку",
    images_filter_name: "Изображения",

    dlg_new_file: "Новый файл",
    dlg_new_folder: "Новая папка",
    dlg_rename_file: "Переименовать файл",
    dlg_rename_folder: "Переименовать папку",
    dlg_delete_file: "Удалить файл?",
    dlg_delete_folder: "Удалить папку?",
    btn_create: "Создать",
    btn_done: "Готово",
    btn_delete: "Удалить",
    btn_delete_all: "Удалить всё",
    btn_cancel: "Отмена",

    settings_title: "⚙ Настройки",
    settings_close_tip: "Закрыть",
    settings_lang: "Язык",
    settings_theme: "Тема",
    settings_font: "Шрифт",
    settings_font_regular: "Обычный",
    settings_font_mono: "Моноширинный",
    settings_text_size: "Размер текста",
    settings_ui_size: "Размер интерфейса",
    settings_hints: "Подсказки",
    settings_show_hints: "Показывать подсказки",
    settings_reset: "Сбросить всё",

    err_folder_not_selected: "Папка не выбрана",
    err_file_exists: "Файл с таким именем уже есть",
    err_folder_exists: "Папка с таким именем уже есть",
    err_target_file_exists: "В целевой папке уже есть файл с таким именем",
    err_target_folder_exists: "В целевой папке уже есть папка с таким именем",
    err_move_into_self: "Нельзя переместить папку внутрь себя",
    err_invalid_delete_path: "Недопустимый путь для удаления",
    err_empty_name: "Имя не может быть пустым",
    err_invalid_chars: "Недопустимые символы в имени",
    err_windows_reserved: "Это системное имя зарезервировано в Windows",
    err_corrupted_image: "Повреждённая картинка",
};

pub static EN: Texts = Texts {
    files_hide: "◀ Files",
    files_show: "▶ Files",
    toggle_files_tip: "Show/hide file list (Ctrl+B)",
    open_folder_btn: "📂 Open folder",
    tab_editor: "📝 Editor",
    tab_map: "🗺 Map",
    settings_tip: "Settings",

    files_header: "Files",
    refresh_tip: "Refresh list",
    new_folder_tip: "New folder",
    new_file_tip: "New file",
    folder_not_selected_dot: "No folder selected.",
    clear_search_tip: "Clear search",
    search_hint: "🔍 file or #text",
    drop_to_root: "📥 To root",
    empty_folder_prompt: "Nothing here yet. Click ➕ to create a file.",
    nothing_found: "Nothing found",
    nothing_found_in_text: "Nothing found in text",

    menu_new_file: "➕ New file",
    menu_new_subfolder: "📁 New subfolder",
    menu_open: "Open",
    menu_show_on_map: "Show on map",
    menu_rename: "Rename",
    menu_move_to: "Move to…",
    menu_root: "📁 Root",
    menu_delete: "🗑 Delete",
    menu_delete_file: "🗑 Delete file",
    menu_delete_folder: "🗑 Delete folder",
    menu_delete_all_arrows: "Delete all arrows for this file",
    menu_delete_arrow: "Delete arrow",
    menu_new_file_here: "➕ New file here",
    menu_reset_view: "Reset view",

    open_folder_to_start: "Open a notes folder to get started.",
    select_file_prompt: "Select a file on the left or on the map.",
    unsaved_badge: "• unsaved",
    image_btn: "🖼 Image",
    image_btn_tip: "Insert image (or drag & drop file / Ctrl+V)",
    editor_placeholder: "Start typing…",
    image_retry_tip: "Click to try loading again",
    menu_zoom_image: "🔍 View large",
    menu_reload_image: "🔄 Reload",
    menu_remove_from_text: "🗑 Remove from text",
    close_btn: "Close",
    drop_image_overlay: "🖼 Drop image to insert into note",
    image_pasted: "Image pasted",
    open_file_for_image_first: "Open a file first to insert an image",

    open_folder_for_map: "Open a folder to view the map.",
    map_hint: "Click — open · drag card — move · drag dot on right — arrow · Right-click — menu (delete, create) · wheel — zoom",
    map_no_txt_files: "No .txt files in this folder",
    status_hotkeys_hint: "Ctrl+S — save · Ctrl+F — search · Ctrl+B — files · Ctrl+M — map",

    pick_folder_title: "Choose notes folder",
    pick_image_title: "Choose image",
    images_filter_name: "Images",

    dlg_new_file: "New file",
    dlg_new_folder: "New folder",
    dlg_rename_file: "Rename file",
    dlg_rename_folder: "Rename folder",
    dlg_delete_file: "Delete file?",
    dlg_delete_folder: "Delete folder?",
    btn_create: "Create",
    btn_done: "Done",
    btn_delete: "Delete",
    btn_delete_all: "Delete all",
    btn_cancel: "Cancel",

    settings_title: "⚙ Settings",
    settings_close_tip: "Close",
    settings_lang: "Language",
    settings_theme: "Theme",
    settings_font: "Font",
    settings_font_regular: "Regular",
    settings_font_mono: "Monospace",
    settings_text_size: "Text size",
    settings_ui_size: "UI size",
    settings_hints: "Hints",
    settings_show_hints: "Show hints",
    settings_reset: "Reset all",

    err_folder_not_selected: "No folder selected",
    err_file_exists: "A file with this name already exists",
    err_folder_exists: "A folder with this name already exists",
    err_target_file_exists: "A file with this name already exists in the target folder",
    err_target_folder_exists: "A folder with this name already exists in the target folder",
    err_move_into_self: "Cannot move a folder into itself",
    err_invalid_delete_path: "Invalid path for deletion",
    err_empty_name: "Name cannot be empty",
    err_invalid_chars: "Invalid characters in name",
    err_windows_reserved: "This name is reserved by Windows",
    err_corrupted_image: "Corrupted image",
};
