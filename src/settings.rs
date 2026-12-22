//! Настройки приложения и цветовые темы.

use crate::i18n::Lang;
use eframe::egui;
use egui::{Color32, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
    Neon,
    Midnight,
    WarmDark,
    TokyoNight,
    TokyoNightStorm,
    TokyoNightMoon,
    TokyoNightDay,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 9] = [
        ThemeKind::Dark,
        ThemeKind::Light,
        ThemeKind::Neon,
        ThemeKind::Midnight,
        ThemeKind::WarmDark,
        ThemeKind::TokyoNight,
        ThemeKind::TokyoNightStorm,
        ThemeKind::TokyoNightMoon,
        ThemeKind::TokyoNightDay,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (ThemeKind::Dark, Lang::Ru) => "Тёмная",
            (ThemeKind::Dark, Lang::En) => "Dark",
            (ThemeKind::Light, Lang::Ru) => "Светлая",
            (ThemeKind::Light, Lang::En) => "Light",
            (ThemeKind::Neon, Lang::Ru) => "Неон",
            (ThemeKind::Neon, Lang::En) => "Neon",
            (ThemeKind::Midnight, Lang::Ru) => "Полночь",
            (ThemeKind::Midnight, Lang::En) => "Midnight",
            (ThemeKind::WarmDark, Lang::Ru) => "Тёплая тёмная",
            (ThemeKind::WarmDark, Lang::En) => "Warm Dark",
            (ThemeKind::TokyoNight, _) => "Tokyo Night",
            (ThemeKind::TokyoNightStorm, _) => "Tokyo Night Storm",
            (ThemeKind::TokyoNightMoon, _) => "Tokyo Night Moon",
            (ThemeKind::TokyoNightDay, _) => "Tokyo Night Day",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub theme: ThemeKind,
    pub font_size: f32,
    pub ui_font_size: f32,
    pub monospace: bool,
    #[serde(alias = "show_map_hint")]
    pub show_hints: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::default(),
            theme: ThemeKind::Dark,
            font_size: 15.0,
            ui_font_size: 14.0,
            monospace: false,
            show_hints: true,
        }
    }
}

impl Settings {
    pub fn font_family(&self) -> egui::FontFamily {
        if self.monospace {
            egui::FontFamily::Monospace
        } else {
            egui::FontFamily::Proportional
        }
    }

    pub fn font_id(&self, size: f32) -> egui::FontId {
        egui::FontId::new(size, self.font_family())
    }

    pub fn editor_font(&self) -> egui::FontId {
        self.font_id(self.font_size.clamp(10.0, 32.0))
    }

    pub fn ui_size(&self) -> f32 {
        self.ui_font_size.clamp(11.0, 22.0)
    }
}

/// Цвета, которые использует карта (и немного — редактор).
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,        // фон центральной области / карты
    pub panel: Color32,     // фон панелей
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,    // основной акцент: выделение, ручки, текущая карточка
    pub accent2: Color32,   // второй акцент: стрелки
    pub node: Color32,
    pub node_hover: Color32,
    pub node_stroke: Color32,
    pub widget: Color32,
    pub widget_hover: Color32,
    pub highlight: Color32, // подсветка найденного текста
    /// Неоновое свечение карточек и стрелок
    pub glow: bool,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn palette(kind: ThemeKind) -> Palette {
    match kind {
        ThemeKind::Dark => Palette {
            dark: true,
            bg: rgb(24, 24, 27),
            panel: rgb(32, 32, 36),
            text: rgb(220, 220, 225),
            weak: rgb(130, 130, 140),
            accent: rgb(90, 150, 240),
            accent2: rgb(170, 170, 180),
            node: rgb(48, 48, 54),
            node_hover: rgb(62, 62, 70),
            node_stroke: rgb(80, 80, 90),
            widget: rgb(48, 48, 54),
            widget_hover: rgb(64, 64, 72),
            highlight: Color32::from_rgba_unmultiplied(240, 200, 60, 90),
            glow: false,
        },
        ThemeKind::Light => Palette {
            dark: false,
            bg: rgb(250, 250, 248),
            panel: rgb(238, 238, 234),
            text: rgb(30, 30, 35),
            weak: rgb(120, 120, 125),
            accent: rgb(40, 110, 220),
            accent2: rgb(90, 90, 100),
            node: rgb(255, 255, 255),
            node_hover: rgb(232, 240, 252),
            node_stroke: rgb(190, 190, 195),
            widget: rgb(225, 225, 220),
            widget_hover: rgb(210, 210, 205),
            highlight: Color32::from_rgba_unmultiplied(255, 210, 0, 110),
            glow: false,
        },
        ThemeKind::Neon => Palette {
            dark: true,
            bg: rgb(8, 8, 16),
            panel: rgb(14, 14, 26),
            text: rgb(228, 228, 255),
            weak: rgb(120, 120, 170),
            accent: rgb(0, 240, 255),
            accent2: rgb(255, 43, 214),
            node: rgb(18, 18, 36),
            node_hover: rgb(28, 28, 56),
            node_stroke: rgb(0, 240, 255),
            widget: rgb(26, 26, 48),
            widget_hover: rgb(40, 40, 72),
            highlight: Color32::from_rgba_unmultiplied(255, 43, 214, 90),
            glow: true,
        },
        ThemeKind::Midnight => Palette {
            dark: true,
            bg: rgb(16, 22, 36),
            panel: rgb(22, 30, 48),
            text: rgb(210, 220, 240),
            weak: rgb(115, 130, 160),
            accent: rgb(110, 160, 255),
            accent2: rgb(140, 160, 200),
            node: rgb(30, 40, 64),
            node_hover: rgb(40, 54, 84),
            node_stroke: rgb(60, 80, 120),
            widget: rgb(32, 44, 70),
            widget_hover: rgb(44, 58, 90),
            highlight: Color32::from_rgba_unmultiplied(110, 160, 255, 90),
            glow: false,
        },
        ThemeKind::WarmDark => Palette {
            dark: true,
            bg: rgb(28, 23, 20),
            panel: rgb(36, 30, 26),
            text: rgb(235, 222, 205),
            weak: rgb(150, 132, 115),
            accent: rgb(230, 160, 60),
            accent2: rgb(200, 150, 110),
            node: rgb(52, 43, 37),
            node_hover: rgb(66, 55, 47),
            node_stroke: rgb(95, 78, 64),
            widget: rgb(52, 43, 37),
            widget_hover: rgb(70, 58, 49),
            highlight: Color32::from_rgba_unmultiplied(230, 160, 60, 90),
            glow: false,
        },
        ThemeKind::TokyoNight => Palette {
            dark: true,
            bg: rgb(26, 27, 38),
            panel: rgb(22, 22, 30),
            text: rgb(192, 202, 245),
            weak: rgb(86, 95, 137),
            accent: rgb(122, 162, 247),
            accent2: rgb(187, 154, 247),
            node: rgb(36, 40, 59),
            node_hover: rgb(47, 53, 73),
            node_stroke: rgb(59, 66, 97),
            widget: rgb(36, 40, 59),
            widget_hover: rgb(51, 58, 85),
            highlight: Color32::from_rgba_unmultiplied(224, 175, 104, 85),
            glow: false,
        },
        ThemeKind::TokyoNightStorm => Palette {
            dark: true,
            bg: rgb(36, 40, 59),
            panel: rgb(31, 35, 53),
            text: rgb(192, 202, 245),
            weak: rgb(115, 122, 162),
            accent: rgb(122, 162, 247),
            accent2: rgb(125, 207, 255),
            node: rgb(41, 46, 66),
            node_hover: rgb(52, 59, 88),
            node_stroke: rgb(65, 72, 104),
            widget: rgb(41, 46, 66),
            widget_hover: rgb(59, 66, 97),
            highlight: Color32::from_rgba_unmultiplied(224, 175, 104, 85),
            glow: false,
        },
        ThemeKind::TokyoNightMoon => Palette {
            dark: true,
            bg: rgb(34, 36, 54),
            panel: rgb(30, 32, 48),
            text: rgb(200, 211, 245),
            weak: rgb(99, 109, 166),
            accent: rgb(130, 170, 255),
            accent2: rgb(192, 153, 255),
            node: rgb(47, 51, 77),
            node_hover: rgb(59, 64, 98),
            node_stroke: rgb(68, 74, 115),
            widget: rgb(47, 51, 77),
            widget_hover: rgb(62, 68, 102),
            highlight: Color32::from_rgba_unmultiplied(255, 199, 119, 85),
            glow: false,
        },
        ThemeKind::TokyoNightDay => Palette {
            dark: false,
            bg: rgb(225, 226, 231),
            panel: rgb(208, 213, 227),
            text: rgb(52, 59, 88),
            weak: rgb(97, 114, 176),
            accent: rgb(46, 125, 233),
            accent2: rgb(120, 71, 189),
            node: rgb(236, 238, 244),
            node_hover: rgb(220, 226, 242),
            node_stroke: rgb(168, 174, 203),
            widget: rgb(196, 200, 218),
            widget_hover: rgb(180, 185, 208),
            highlight: Color32::from_rgba_unmultiplied(235, 190, 70, 115),
            glow: false,
        },
    }
}

/// Применяет тему, шрифт и размер шрифта интерфейса ко всему приложению.
pub fn apply(ctx: &egui::Context, s: &Settings) {
    let p = palette(s.theme);
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.weak);
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.widget;
    v.text_edit_bg_color = Some(p.bg);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(if p.dark { 0.45 } else { 0.35 });
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.window_stroke = Stroke::new(1.0, p.node_stroke.gamma_multiply(0.6));

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.widget_hover);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    for (wv, fill) in [
        (&mut w.inactive, p.widget),
        (&mut w.hovered, p.widget_hover),
        (&mut w.active, p.widget_hover),
        (&mut w.open, p.widget_hover),
    ] {
        wv.bg_fill = fill;
        wv.weak_bg_fill = fill;
        wv.fg_stroke = Stroke::new(1.0, p.text);
    }
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.active.fg_stroke = Stroke::new(2.0, p.accent);
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.7));
    w.active.bg_stroke = Stroke::new(1.0, p.accent);

    let fam = s.font_family();
    let base = s.ui_size();
    ctx.all_styles_mut(|style| {
        use egui::{FontId, TextStyle};
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new((base * 0.78).round().max(9.0), fam.clone()),
        );
        style.text_styles.insert(TextStyle::Body, FontId::new(base, fam.clone()));
        style.text_styles.insert(TextStyle::Button, FontId::new(base, fam.clone()));
        style.text_styles.insert(TextStyle::Monospace, FontId::new(base, egui::FontFamily::Monospace));
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new((base * 1.35).round(), fam.clone()),
        );
        style.spacing.interact_size.y = (base * 1.35).round().max(18.0);
    });

    ctx.set_theme(if p.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.set_visuals_of(if p.dark { egui::Theme::Dark } else { egui::Theme::Light }, v);
}

/// Окно настроек. Возвращает true, если что-то поменялось.
pub fn window(ctx: &egui::Context, open: &mut bool, s: &mut Settings) -> bool {
    if !*open {
        return false;
    }
    let mut changed = false;
    let mut close_clicked = false;
    egui::Window::new("settings_window")
        .id(egui::Id::unique("settings_window"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            let t = s.lang.tr();
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.strong(egui::RichText::new(t.settings_title).size((s.ui_size() * 1.15).round()));
                },
                |ui| {
                    if ui.small_button("×").on_hover_text(t.settings_close_tip).clicked() {
                        close_clicked = true;
                    }
                },
            );
            ui.separator();
            ui.add_space(2.0);

            egui::Grid::new("settings_grid")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label(t.settings_lang);
                    egui::ComboBox::from_id_salt("lang")
                        .selected_text(s.lang.native_name())
                        .show_ui(ui, |ui| {
                            for l in Lang::ALL {
                                changed |= ui.selectable_value(&mut s.lang, l, l.native_name()).changed();
                            }
                        });
                    ui.end_row();

                    let lang = s.lang;
                    let t = lang.tr();

                    ui.label(t.settings_theme);
                    egui::ComboBox::from_id_salt("theme")
                        .selected_text(s.theme.label(lang))
                        .show_ui(ui, |ui| {
                            for th in ThemeKind::ALL {
                                changed |= ui.selectable_value(&mut s.theme, th, th.label(lang)).changed();
                            }
                        });
                    ui.end_row();

                    ui.label(t.settings_font);
                    ui.horizontal(|ui| {
                        changed |= ui.radio_value(&mut s.monospace, false, t.settings_font_regular).changed();
                        changed |= ui.radio_value(&mut s.monospace, true, t.settings_font_mono).changed();
                    });
                    ui.end_row();

                    ui.label(t.settings_text_size);
                    changed |= ui.add(egui::Slider::new(&mut s.font_size, 10.0..=32.0).step_by(1.0)).changed();
                    ui.end_row();

                    ui.label(t.settings_ui_size);
                    changed |= ui.add(egui::Slider::new(&mut s.ui_font_size, 11.0..=22.0).step_by(1.0)).changed();
                    ui.end_row();

                    ui.label(t.settings_hints);
                    changed |= ui.checkbox(&mut s.show_hints, t.settings_show_hints).changed();
                    ui.end_row();
                });
            ui.add_space(6.0);
            if ui.button(s.lang.tr().settings_reset).clicked() {
                let keep_lang = s.lang;
                *s = Settings {
                    lang: keep_lang,
                    ..Settings::default()
                };
                changed = true;
            }
        });
    if close_clicked {
        *open = false;
    }
    changed
}
