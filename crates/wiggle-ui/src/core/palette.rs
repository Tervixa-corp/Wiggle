//! The colour tokens, transcribed from Freebuff Desktop's real matte shell
//! and Classic OpenCode v2 themes.

use super::settings::Settings;
use slint::{Brush, Color, ComponentHandle};

/// Straight RGBA, 0-255.
pub type Rgba = (u8, u8, u8, u8);

/// Palette preview descriptor for Appearance settings cards.
#[derive(Debug, Clone)]
pub struct PalettePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub is_light: bool,
    pub swatch_bg: Rgba,
    pub swatch_panel: Rgba,
    pub swatch_accent: Rgba,
}

pub fn presets() -> &'static [PalettePreset] {
    &[
        PalettePreset {
            id: "freebuff",
            label: "Freebuff Matte Dark",
            description: "Matte charcoal & sage green",
            is_light: false,
            swatch_bg: (0x1a, 0x1b, 0x1b, 255),
            swatch_panel: (0x12, 0x13, 0x12, 255),
            swatch_accent: (0x6d, 0xa3, 0x4d, 255),
        },
        PalettePreset {
            id: "freebuff-light",
            label: "Freebuff Porcelain",
            description: "Crisp matte porcelain",
            is_light: true,
            swatch_bg: (0xed, 0xee, 0xed, 255),
            swatch_panel: (0xf9, 0xfa, 0xf9, 255),
            swatch_accent: (0x50, 0x7e, 0x35, 255),
        },
        PalettePreset {
            id: "nord",
            label: "Nord",
            description: "Arctic frost blue",
            is_light: false,
            swatch_bg: (0x2e, 0x34, 0x40, 255),
            swatch_panel: (0x26, 0x2b, 0x35, 255),
            swatch_accent: (0x88, 0xc0, 0xd0, 255),
        },
        PalettePreset {
            id: "dracula",
            label: "Dracula",
            description: "Vibrant violet dark",
            is_light: false,
            swatch_bg: (0x28, 0x2a, 0x36, 255),
            swatch_panel: (0x1e, 0x1f, 0x29, 255),
            swatch_accent: (0xbd, 0x93, 0xf9, 255),
        },
        PalettePreset {
            id: "tokyo-night",
            label: "Tokyo Night",
            description: "Deep electric indigo",
            is_light: false,
            swatch_bg: (0x1a, 0x1b, 0x26, 255),
            swatch_panel: (0x13, 0x14, 0x1c, 255),
            swatch_accent: (0x7a, 0xa2, 0xf7, 255),
        },
        PalettePreset {
            id: "gruvbox",
            label: "Gruvbox",
            description: "Warm amber retro",
            is_light: false,
            swatch_bg: (0x28, 0x28, 0x28, 255),
            swatch_panel: (0x1b, 0x1b, 0x1b, 255),
            swatch_accent: (0xd7, 0x99, 0x21, 255),
        },
        PalettePreset {
            id: "one-dark",
            label: "One Dark",
            description: "Balanced studio slate",
            is_light: false,
            swatch_bg: (0x28, 0x2c, 0x34, 255),
            swatch_panel: (0x1e, 0x21, 0x27, 255),
            swatch_accent: (0x61, 0xaf, 0xef, 255),
        },
        PalettePreset {
            id: "catppuccin",
            label: "Catppuccin Mocha",
            description: "Pastel lavender dark",
            is_light: false,
            swatch_bg: (0x1e, 0x1e, 0x2e, 255),
            swatch_panel: (0x15, 0x15, 0x1f, 255),
            swatch_accent: (0xcb, 0xa6, 0xf7, 255),
        },
        PalettePreset {
            id: "catppuccin-latte",
            label: "Catppuccin Latte",
            description: "Warm pastel light",
            is_light: true,
            swatch_bg: (0xef, 0xf1, 0xf5, 255),
            swatch_panel: (0xe6, 0xe9, 0xef, 255),
            swatch_accent: (0x88, 0x39, 0xef, 255),
        },
        PalettePreset {
            id: "rose-pine",
            label: "Rose Pine",
            description: "Muted rose & pine",
            is_light: false,
            swatch_bg: (0x19, 0x17, 0x24, 255),
            swatch_panel: (0x13, 0x11, 0x1c, 255),
            swatch_accent: (0xeb, 0xbc, 0xba, 255),
        },
        PalettePreset {
            id: "solarized-light",
            label: "Solarized Light",
            description: "Warm archival paper",
            is_light: true,
            swatch_bg: (0xfd, 0xf6, 0xe3, 255),
            swatch_panel: (0xf3, 0xec, 0xd9, 255),
            swatch_accent: (0x26, 0x8b, 0xd2, 255),
        },
        PalettePreset {
            id: "midnight-blue",
            label: "Midnight Blue",
            description: "Deep navy cobalt",
            is_light: false,
            swatch_bg: (0x0f, 0x16, 0x26, 255),
            swatch_panel: (0x0a, 0x10, 0x1c, 255),
            swatch_accent: (0x5b, 0x8c, 0xff, 255),
        },
        PalettePreset {
            id: "cyberpunk",
            label: "Cyberpunk",
            description: "Neon magenta over ultraviolet",
            is_light: false,
            swatch_bg: (0x0d, 0x02, 0x21, 255),
            swatch_panel: (0x08, 0x01, 0x15, 255),
            swatch_accent: (0xff, 0x2a, 0x6d, 255),
        },
        PalettePreset {
            id: "vaporwave",
            label: "Vaporwave",
            description: "Retro pastel dusk",
            is_light: false,
            swatch_bg: (0x2b, 0x0f, 0x3a, 255),
            swatch_panel: (0x20, 0x0b, 0x2b, 255),
            swatch_accent: (0xff, 0x71, 0xce, 255),
        },
        PalettePreset {
            id: "amber-crt",
            label: "Amber CRT",
            description: "Classic monochrome phosphor",
            is_light: false,
            swatch_bg: (0x1a, 0x12, 0x00, 255),
            swatch_panel: (0x12, 0x0c, 0x00, 255),
            swatch_accent: (0xff, 0xb0, 0x00, 255),
        },
        PalettePreset {
            id: "matrix",
            label: "Matrix",
            description: "Terminal green glow",
            is_light: false,
            swatch_bg: (0x0a, 0x0e, 0x0a, 255),
            swatch_panel: (0x05, 0x08, 0x05, 255),
            swatch_accent: (0x00, 0xff, 0x41, 255),
        },
        PalettePreset {
            id: "high-contrast",
            label: "High Contrast",
            description: "Maximum legibility",
            is_light: false,
            swatch_bg: (0x00, 0x00, 0x00, 255),
            swatch_panel: (0x0a, 0x0a, 0x0a, 255),
            swatch_accent: (0xff, 0xff, 0x00, 255),
        },
    ]
}

/// The colour tokens that mirror the CSS custom properties in the two shells.
#[derive(Debug, Clone)]
pub struct Palette {
    pub bg: Rgba,
    pub panel: Rgba,
    pub chrome: Rgba,
    pub surface: Rgba,
    pub surface_2: Rgba,
    pub raised: Rgba,
    pub track: Rgba,
    pub ledge: Rgba,
    pub float: Rgba,
    pub text: Rgba,
    pub text_2: Rgba,
    pub text_3: Rgba,
    pub text_4: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub brand_soft: Rgba,
    pub selection: Rgba,
    pub line: Rgba,
    pub line_strong: Rgba,
    pub focus: Rgba,
    pub add: Rgba,
    pub del: Rgba,
    pub warn: Rgba,
    /// Ink for text drawn on `warn`. Amber needs dark ink in both themes, so a
    /// fixed white glyph was unreadable in light mode.
    pub on_warn: Rgba,
    pub on_danger: Rgba,
    pub danger: Rgba,
}

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    (r, g, b, 255)
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    (r, g, b, a)
}

/// Real Freebuff Desktop matte dark theme:
///   --shell-base: #1a1b1b, --workspace-surface: #121312,
///   --tab-track: #222622, --popover: #161816,
///   --brand-2: #6da34d, --brand-dim: #578c32.
fn modern_dark() -> Palette {
    Palette {
        bg: rgb(0x1a, 0x1b, 0x1b),
        panel: rgb(0x12, 0x13, 0x12),
        chrome: rgb(0x1a, 0x1b, 0x1b),
        surface: rgb(0x17, 0x19, 0x17),
        surface_2: rgb(0x1b, 0x1e, 0x1b),
        raised: rgb(0x22, 0x25, 0x22),
        track: rgb(0x22, 0x26, 0x22),
        ledge: rgb(0x31, 0x35, 0x31),
        float: rgb(0x16, 0x18, 0x16),
        text: rgb(0xeb, 0xec, 0xea),
        text_2: rgb(0xa3, 0xa8, 0xa2),
        text_3: rgb(0x79, 0x7e, 0x79),
        text_4: rgb(0x5b, 0x60, 0x5b),
        accent: rgb(0x6d, 0xa3, 0x4d),
        on_accent: rgb(0xff, 0xff, 0xff),
        brand_soft: rgb(0x57, 0x8c, 0x32),
        selection: rgba(0xeb, 0xec, 0xea, 28),
        line: rgb(0x28, 0x2b, 0x28),
        line_strong: rgb(0x3a, 0x3f, 0x3a),
        focus: rgb(0x6d, 0xa3, 0x4d),
        add: rgba(0x6d, 0xa3, 0x4d, 36),
        del: rgba(0xcf, 0x2f, 0x2f, 40),
        warn: rgb(0xf5, 0x9e, 0x0b),
        on_warn: rgb(0x11, 0x11, 0x11),
        on_danger: rgb(0xff, 0xff, 0xff),
        danger: rgb(0xcf, 0x2f, 0x2f),
    }
}

/// Real Freebuff Desktop matte light theme (`--shell-base: #edeeed`, `--workspace-surface: #f9faf9`).
fn modern_light() -> Palette {
    Palette {
        bg: rgb(0xed, 0xee, 0xed),
        panel: rgb(0xf9, 0xfa, 0xf9),
        chrome: rgb(0xed, 0xee, 0xed),
        surface: rgb(0xff, 0xff, 0xff),
        surface_2: rgb(0xf4, 0xf6, 0xf4),
        raised: rgb(0xff, 0xff, 0xff),
        track: rgb(0xe4, 0xe7, 0xe4),
        ledge: rgb(0xd0, 0xd4, 0xd0),
        float: rgb(0xff, 0xff, 0xff),
        text: rgb(0x18, 0x1a, 0x19),
        text_2: rgb(0x51, 0x54, 0x52),
        text_3: rgb(0x70, 0x74, 0x70),
        text_4: rgb(0x8a, 0x8e, 0x8a),
        accent: rgb(0x50, 0x7e, 0x35),
        on_accent: rgb(0xff, 0xff, 0xff),
        brand_soft: rgb(0x6d, 0xa3, 0x4d),
        selection: rgba(0x18, 0x1a, 0x19, 26),
        line: rgb(0xe3, 0xe5, 0xe3),
        line_strong: rgb(0xcc, 0xd1, 0xcc),
        focus: rgb(0x50, 0x7e, 0x35),
        add: rgba(0x50, 0x7e, 0x35, 34),
        del: rgba(0xcf, 0x46, 0x46, 40),
        warn: rgb(0xd9, 0x8b, 0x0a),
        on_warn: rgb(0x11, 0x11, 0x11),
        on_danger: rgb(0xff, 0xff, 0xff),
        danger: rgb(0xcf, 0x46, 0x46),
    }
}

fn classic_dark() -> Palette {
    Palette {
        bg: rgb(0x16, 0x16, 0x16),
        panel: rgb(0x24, 0x24, 0x24),
        chrome: rgb(0x24, 0x24, 0x24),
        surface: rgb(0x3a, 0x3a, 0x3a),
        surface_2: rgb(0x2e, 0x2e, 0x2e),
        raised: rgb(0x3a, 0x3a, 0x3a),
        track: rgb(0x2e, 0x2e, 0x2e),
        ledge: rgb(0x40, 0x40, 0x40),
        float: rgb(0x2e, 0x2e, 0x2e),
        text: rgb(0xfa, 0xfa, 0xfa),
        text_2: rgb(0xae, 0xae, 0xae),
        text_3: rgb(0x80, 0x80, 0x80),
        text_4: rgb(0x5c, 0x5c, 0x5c),
        accent: rgb(0xfa, 0xfa, 0xfa),
        on_accent: rgb(0x16, 0x16, 0x16),
        brand_soft: rgb(0x3a, 0x3a, 0x3a),
        selection: rgba(0xfa, 0xfa, 0xfa, 26),
        line: rgba(0xfa, 0xfa, 0xfa, 20),
        line_strong: rgba(0xfa, 0xfa, 0xfa, 31),
        focus: rgb(0x5b, 0x7c, 0xfa),
        add: rgba(0xfa, 0xfa, 0xfa, 15),
        del: rgba(0xfa, 0xfa, 0xfa, 15),
        warn: rgb(0xdb, 0xdb, 0xdb),
        on_warn: rgb(0x16, 0x16, 0x16),
        on_danger: rgb(0xff, 0xff, 0xff),
        danger: rgb(0xcf, 0x2f, 0x2f),
    }
}

fn classic_obsidian() -> Palette {
    let mut p = classic_dark();
    p.bg = rgb(0x0b, 0x0b, 0x0b);
    p.panel = rgb(0x13, 0x13, 0x13);
    p.chrome = rgb(0x13, 0x13, 0x13);
    p.surface = rgb(0x2a, 0x2a, 0x2a);
    p.surface_2 = rgb(0x1c, 0x1c, 0x1c);
    p
}

fn classic_midnight() -> Palette {
    let mut p = classic_dark();
    p.bg = rgb(0x0b, 0x0d, 0x12);
    p.panel = rgb(0x12, 0x15, 0x1c);
    p.chrome = rgb(0x12, 0x15, 0x1c);
    p.surface = rgb(0x1e, 0x24, 0x33);
    p.surface_2 = rgb(0x18, 0x1d, 0x27);
    p.text = rgb(0xe8, 0xee, 0xf8);
    p.text_2 = rgb(0xa9, 0xb5, 0xc7);
    p
}

fn classic_light() -> Palette {
    Palette {
        bg: rgb(0xf2, 0xed, 0xe1),
        panel: rgb(0xfa, 0xf6, 0xec),
        chrome: rgb(0xfa, 0xf6, 0xec),
        surface: rgb(0xef, 0xe7, 0xd7),
        surface_2: rgb(0xe7, 0xdd, 0xc9),
        raised: rgb(0xe7, 0xdd, 0xc9),
        track: rgb(0xe7, 0xdd, 0xc9),
        ledge: rgb(0xd0, 0xc5, 0xaf),
        float: rgb(0xe7, 0xdd, 0xc9),
        text: rgb(0x24, 0x24, 0x24),
        text_2: rgb(0x5c, 0x5c, 0x5c),
        text_3: rgb(0x80, 0x80, 0x80),
        text_4: rgb(0x80, 0x80, 0x80),
        accent: rgb(0x24, 0x24, 0x24),
        on_accent: rgb(0xfa, 0xf6, 0xec),
        brand_soft: rgb(0xe7, 0xdd, 0xc9),
        selection: rgba(0x2f, 0x56, 0xd6, 26),
        line: rgba(0x24, 0x1e, 0x16, 20),
        line_strong: rgba(0x24, 0x1e, 0x16, 31),
        focus: rgb(0x2f, 0x56, 0xd6),
        add: rgba(0x3c, 0x7a, 0x42, 26),
        del: rgba(0xb0, 0x3c, 0x2c, 26),
        warn: rgb(0x8a, 0x5a, 0x00),
        on_warn: rgb(0xfa, 0xf6, 0xec),
        on_danger: rgb(0xff, 0xff, 0xff),
        danger: rgb(0xb0, 0x3c, 0x2c),
    }
}

fn premium(id: &str, mut p: Palette) -> Palette {
    let v: [u32; 12] = match id {
        "nord" => [
            0x2e3440, 0x262b35, 0x272c36, 0x3b4252, 0x434c5e, 0x4c566a, 0x3b4252, 0xeceff4,
            0xd8dee9, 0xaebacf, 0x88c0d0, 0x5e81ac,
        ],
        "dracula" => [
            0x282a36, 0x1e1f29, 0x21222c, 0x2d2f3d, 0x343746, 0x424450, 0x3c3f51, 0xf8f8f2,
            0xc0c6d4, 0x9aa0b0, 0xbd93f9, 0x8f6fd0,
        ],
        "tokyo-night" => [
            0x1a1b26, 0x13141c, 0x16161e, 0x1f2335, 0x24283b, 0x2f3549, 0x2a2e42, 0xc0caf5,
            0xa9b1d6, 0x7a83a3, 0x7aa2f7, 0x5a7fd6,
        ],
        "gruvbox" => [
            0x282828, 0x1b1b1b, 0x1d2021, 0x32302f, 0x3c3836, 0x504945, 0x403c39, 0xebdbb2,
            0xd5c4a1, 0xbdae93, 0xd79921, 0xb07d0a,
        ],
        "one-dark" => [
            0x282c34, 0x1e2127, 0x21252b, 0x2f343d, 0x353b45, 0x3e4451, 0x333842, 0xabb2bf,
            0x9aa3b0, 0x7f8794, 0x61afef, 0x4a8fd0,
        ],
        "catppuccin" => [
            0x1e1e2e, 0x15151f, 0x181825, 0x24273a, 0x313244, 0x45475a, 0x2c2f42, 0xcdd6f4,
            0xbac2de, 0xa6adc8, 0xcba6f7, 0xa07fd0,
        ],
        "catppuccin-latte" => [
            0xeff1f5, 0xe6e9ef, 0xe6e9ef, 0xffffff, 0xffffff, 0xdce0e8, 0xccd0da, 0x4c4f69,
            0x5c5f77, 0x8c8fa1, 0x8839ef, 0x7029c7,
        ],
        "rose-pine" => [
            0x191724, 0x13111c, 0x16141f, 0x1f1d2e, 0x26233a, 0x2a2740, 0x26233a, 0xe0def4,
            0xc8c5df, 0x908caa, 0xebbcba, 0xc69f9d,
        ],
        "solarized-light" => [
            0xfdf6e3, 0xf3ecd9, 0xeee8d5, 0xfffbf0, 0xfffbf0, 0xe6dfc9, 0xddd6c1, 0x586e75,
            0x657b83, 0x93a1a1, 0x268bd2, 0x1f6fa8,
        ],
        "cyberpunk" => [
            0x0d0221, 0x080115, 0x090118, 0x150733, 0x1b0a42, 0x241153, 0x2c1a5e, 0xe6f7ff,
            0xa8c6e0, 0x7c93ad, 0xff2a6d, 0xd1144f,
        ],
        "matrix" => [
            0x0a0e0a, 0x050805, 0x060906, 0x0f150f, 0x131c13, 0x182418, 0x1d2b1d, 0xd7ffd7,
            0x8fbf8f, 0x5f8f5f, 0x00ff41, 0x00b32e,
        ],
        "amber-crt" => [
            0x1a1200, 0x120c00, 0x140e00, 0x201703, 0x281d05, 0x322509, 0x3a2b0b, 0xffd27a,
            0xd9a94f, 0xa37f38, 0xffb000, 0xcc8c00,
        ],
        "vaporwave" => [
            0x2b0f3a, 0x200b2b, 0x220b2e, 0x341245, 0x3d1650, 0x4a1b61, 0x4e1f66, 0xf8e8ff,
            0xd9b8ea, 0xa984bd, 0xff71ce, 0xd94fa9,
        ],
        "midnight-blue" => [
            0x0f1626, 0x0a101c, 0x0b1120, 0x141d31, 0x18233b, 0x1e2b48, 0x22304f, 0xe2e8f4,
            0xaebacf, 0x7d8aa3, 0x5b8cff, 0x3f6fe0,
        ],
        "high-contrast" => [
            0x000000, 0x000000, 0x000000, 0x0a0a0a, 0x111111, 0x171717, 0x4d4d4d, 0xffffff,
            0xe0e0e0, 0xb8b8b8, 0xffff00, 0xffff00,
        ],
        _ => return p,
    };
    let c = |i: usize| ((v[i] >> 16) as u8, (v[i] >> 8) as u8, v[i] as u8, 255u8);
    p.bg = c(0);
    p.panel = c(1);
    p.chrome = c(2);
    p.surface = c(3);
    p.surface_2 = c(4);
    p.raised = c(5);
    p.track = c(5);
    p.float = c(3);
    p.line = c(6);
    p.ledge = (c(7).0, c(7).1, c(7).2, 48);
    p.line_strong = (c(7).0, c(7).1, c(7).2, 54);
    p.text = c(7);
    p.text_2 = c(8);
    p.text_3 = c(9);
    p.text_4 = c(9);
    p.accent = c(10);
    p.brand_soft = c(11);
    p.focus = c(10);
    p.on_accent = if id == "high-contrast" {
        rgb(0, 0, 0)
    } else {
        rgb(255, 255, 255)
    };
    p.selection = (c(7).0, c(7).1, c(7).2, 30);
    p.add = (c(10).0, c(10).1, c(10).2, 36);
    p
}

pub fn resolve(settings: &Settings) -> Palette {
    let mut palette = if settings.shell() == "modern" {
        match settings.theme.as_str() {
            "light" | "porcelain" => premium(&settings.ui_palette, modern_light()),
            _ => premium(&settings.ui_palette, modern_dark()),
        }
    } else {
        match settings.theme.as_str() {
            "obsidian" => classic_obsidian(),
            "midnight" => classic_midnight(),
            "light" | "porcelain" => classic_light(),
            _ => classic_dark(),
        }
    };
    if settings.contrast == "strong" {
        palette.line = palette.line_strong;
        palette.text_2 = palette.text;
    }
    palette
}

fn tint(rgba: Rgba, alpha: u8) -> Rgba {
    (rgba.0, rgba.1, rgba.2, alpha)
}

/// Push the resolved palette and shell geometry into the Slint `Theme` global.
pub fn apply(ui: &crate::AppWindow, settings: &Settings) {
    let palette = resolve(settings);
    let theme = ui.global::<crate::Theme>();
    let modern = settings.shell() == "modern";

    theme.set_bg(brush(palette.bg));
    theme.set_panel(brush(palette.panel));
    theme.set_raised(brush(palette.raised));
    theme.set_track(brush(palette.track));
    theme.set_ledge(brush(palette.ledge));
    theme.set_float(brush(palette.float));
    theme.set_surface(brush(palette.surface));
    theme.set_surface_2(brush(palette.surface_2));
    theme.set_line(brush(palette.line));
    theme.set_line_strong(brush(palette.line_strong));
    theme.set_text(brush(palette.text));
    theme.set_text_2(brush(palette.text_2));
    theme.set_text_3(brush(palette.text_3));
    theme.set_text_4(brush(palette.text_4));
    theme.set_accent(brush(palette.accent));
    theme.set_on_accent(brush(palette.on_accent));
    theme.set_brand_soft(brush(palette.brand_soft));
    theme.set_selection(brush(palette.selection));
    theme.set_focus(brush(palette.focus));
    theme.set_add(brush(palette.add));
    theme.set_del(brush(palette.del));
    theme.set_warn(brush(palette.warn));
    theme.set_on_warn(brush(palette.on_warn));
    theme.set_on_danger(brush(palette.on_danger));
    theme.set_danger(brush(palette.danger));

    if palette.bg.0 < 128 {
        theme.set_code_bg(brush(rgb(0x0d, 0x0f, 0x0e)));
        theme.set_diff_add(brush(rgb(0x7a, 0xcc, 0x35)));
        theme.set_diff_del(brush(rgb(0xe5, 0x73, 0x73)));
        theme.set_diff_add_bg(brush(rgba(0x4b, 0x99, 0x2c, 42)));
        theme.set_diff_del_bg(brush(rgba(0xcf, 0x2f, 0x2f, 44)));
    } else {
        theme.set_code_bg(brush(rgb(0xf4, 0xf5, 0xf4)));
        theme.set_diff_add(brush(rgb(0x2e, 0x7d, 0x32)));
        theme.set_diff_del(brush(rgb(0xc5, 0x30, 0x30)));
        theme.set_diff_add_bg(brush(rgba(0x4a, 0x9e, 0x1c, 24)));
        theme.set_diff_del_bg(brush(rgba(0xc5, 0x30, 0x30, 24)));
    }

    theme.set_surface_1(brush(tint(palette.text, 10)));
    theme.set_surface_3(brush(tint(palette.text, 24)));

    let meter = if palette.bg.0 < 128 {
        rgb(0x5a, 0xbe, 0x72)
    } else {
        rgb(0x2b, 0x8a, 0x4b)
    };
    theme.set_meter(brush(meter));

    let compact = settings.is_compact();
    if modern {
        theme.set_rail(52.0);
        theme.set_tabbar(44.0);
        theme.set_corner(18.0);
        theme.set_sidebar_w(264.0);
        theme.set_aux_w(384.0);
        theme.set_status_h(22.0);
        theme.set_gap(0.0);
        theme.set_radius_sm(6.0);
        theme.set_radius_md(8.0);
        theme.set_radius_lg(12.0);
        theme.set_row_height(if compact { 28.0 } else { 32.0 });
    } else {
        theme.set_rail(0.0);
        theme.set_tabbar(30.0);
        theme.set_corner(10.0);
        theme.set_sidebar_w(240.0);
        theme.set_aux_w(300.0);
        theme.set_status_h(26.0);
        theme.set_gap(3.0);
        theme.set_radius_sm(4.0);
        theme.set_radius_md(6.0);
        theme.set_radius_lg(10.0);
        theme.set_row_height(if compact { 32.0 } else { 40.0 });
    }
    theme.set_inset(8.0);
    theme.set_caption_height(30.0);
    theme.set_compact(compact);
    theme.set_motion(!settings.reduce_motion());
    theme.set_zoom(settings.ui_zoom.clamp(50, 250) as i32);
}

impl Settings {
    pub fn reduce_motion(&self) -> bool {
        false
    }
}

/// Convert an `Rgba` tuple into a `slint::Brush::SolidColor`.
pub fn brush(rgba: Rgba) -> Brush {
    Brush::SolidColor(Color::from_argb_u8(rgba.3, rgba.0, rgba.1, rgba.2))
}
