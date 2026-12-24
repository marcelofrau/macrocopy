//! Visual themes blending Windows XP / 95 vibrant titlebars with Severance (Lumon MDR) palettes.

use gpui::{Background, Hsla, Rgba, linear_color_stop, linear_gradient, rgb, rgba};
use macrocopy_core::job::ThemeMode;

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub mode: ThemeMode,
    pub bg_app: Rgba,
    pub bg_panel: Rgba,
    pub bg_card: Rgba,
    pub bg_elevated: Rgba,
    pub bg_row_alt: Rgba,
    pub bg_hover: Rgba,
    pub bg_selected: Rgba,
    // High-contrast inverted selection highlight (for drives & prominent list rows)
    pub sel_fill: Rgba,
    pub sel_text: Rgba,
    pub sel_muted: Rgba,
    pub sel_track: Rgba,
    pub border: Rgba,
    pub border_accent: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent_teal: Rgba,
    pub accent_teal_soft: Rgba,
    pub accent_amber: Rgba,
    pub accent_green: Rgba,
    pub accent_red: Rgba,
    pub accent_blue: Rgba,
    // Vibrant Windows XP / 95-inspired gradient titlebar tokens
    pub titlebar_start: Hsla,
    pub titlebar_end: Hsla,
    pub titlebar_text: Rgba,
    pub titlebar_muted: Rgba,
    pub titlebar_hover: Rgba,
    pub titlebar_border: Rgba,
    // Live chart colors
    pub chart_line: Hsla,
    pub chart_fill_top: Hsla,
    pub chart_fill_bot: Hsla,
    pub chart_grid: Hsla,
}

impl Theme {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::LumonDark => Self {
                mode,
                bg_app: rgb(0x09131c),
                bg_panel: rgb(0x0e1d2a),
                bg_card: rgb(0x132636),
                bg_elevated: rgb(0x193145),
                bg_row_alt: rgb(0x0c1924),
                bg_hover: rgb(0x1b374e),
                bg_selected: rgb(0x164458),
                sel_fill: rgb(0x2dd4bf),
                sel_text: rgb(0x06131c),
                sel_muted: rgb(0x0c2d3a),
                sel_track: rgba(0x06131c38),
                border: rgb(0x224159),
                border_accent: rgb(0x2dd4bf),
                text_primary: rgb(0xe8f5f8),
                text_secondary: rgb(0x9ac1cf),
                text_muted: rgb(0x64889a),
                accent_teal: rgb(0x2dd4bf),
                accent_teal_soft: rgba(0x2dd4bf26),
                accent_amber: rgb(0xf59e0b),
                accent_green: rgb(0x34d399),
                accent_red: rgb(0xf87171),
                accent_blue: rgb(0x38bdf8),
                titlebar_start: rgb(0x0c4a7a).into(),
                titlebar_end: rgb(0x0f8b8d).into(),
                titlebar_text: rgb(0xffffff),
                titlebar_muted: rgb(0xb8ecf2),
                titlebar_hover: rgba(0xffffff26),
                titlebar_border: rgb(0x22a6b3),
                chart_line: rgb(0x5eead4).into(),
                chart_fill_top: rgba(0x2dd4bf55).into(),
                chart_fill_bot: rgba(0x2dd4bf05).into(),
                chart_grid: rgba(0x64b5c420).into(),
            },
            ThemeMode::XpDaylight => Self {
                mode,
                bg_app: rgb(0xeaf1f8),
                bg_panel: rgb(0xf4f8fc),
                bg_card: rgb(0xffffff),
                bg_elevated: rgb(0xe2ecf7),
                bg_row_alt: rgb(0xf7fafd),
                bg_hover: rgb(0xdbe9f9),
                bg_selected: rgb(0xc8e4f7),
                sel_fill: rgb(0x1366d6),
                sel_text: rgb(0xffffff),
                sel_muted: rgb(0xd8ebff),
                sel_track: rgba(0xffffff42),
                border: rgb(0xbfd2e6),
                border_accent: rgb(0x0f8fa0),
                text_primary: rgb(0x0f2537),
                text_secondary: rgb(0x3b5870),
                text_muted: rgb(0x698499),
                accent_teal: rgb(0x0d9488),
                accent_teal_soft: rgba(0x0d94881e),
                accent_amber: rgb(0xd97706),
                accent_green: rgb(0x059669),
                accent_red: rgb(0xdc2626),
                accent_blue: rgb(0x0284c7),
                // Classic Windows XP Luna Royal Blue vibrant gradient!
                titlebar_start: rgb(0x094bc4).into(),
                titlebar_end: rgb(0x2a8af7).into(),
                titlebar_text: rgb(0xffffff),
                titlebar_muted: rgb(0xd6ebff),
                titlebar_hover: rgba(0xffffff30),
                titlebar_border: rgb(0x073da3),
                chart_line: rgb(0x0d9488).into(),
                chart_fill_top: rgba(0x0d948844).into(),
                chart_fill_bot: rgba(0x0d948806).into(),
                chart_grid: rgba(0x0f253718).into(),
            },
            ThemeMode::MdrTerminal => Self {
                mode,
                bg_app: rgb(0x040d11),
                bg_panel: rgb(0x07171e),
                bg_card: rgb(0x0a212b),
                bg_elevated: rgb(0x0f2e3b),
                bg_row_alt: rgb(0x061319),
                bg_hover: rgb(0x133949),
                bg_selected: rgb(0x124752),
                sel_fill: rgb(0x52f2d8),
                sel_text: rgb(0x030e12),
                sel_muted: rgb(0x0a2e33),
                sel_track: rgba(0x030e1240),
                border: rgb(0x1b4e5c),
                border_accent: rgb(0x67f8e0),
                text_primary: rgb(0xd6fff6),
                text_secondary: rgb(0x7cd8cc),
                text_muted: rgb(0x478a88),
                accent_teal: rgb(0x52f2d8),
                accent_teal_soft: rgba(0x52f2d828),
                accent_amber: rgb(0xfbbf24),
                accent_green: rgb(0x4ade80),
                accent_red: rgb(0xfb7185),
                accent_blue: rgb(0x60a5fa),
                titlebar_start: rgb(0x064e44).into(),
                titlebar_end: rgb(0x0f9b86).into(),
                titlebar_text: rgb(0xe8fffb),
                titlebar_muted: rgb(0x9ff5e8),
                titlebar_hover: rgba(0xffffff24),
                titlebar_border: rgb(0x2dd4bf),
                chart_line: rgb(0x67f8e0).into(),
                chart_fill_top: rgba(0x52f2d858).into(),
                chart_fill_bot: rgba(0x52f2d806).into(),
                chart_grid: rgba(0x52f2d824).into(),
            },
        }
    }

    // --- Early-2000s / Windows XP Glossy Bevel Gradient Helpers ---

    /// Subtle metallic/glass vertical sheen for the WinRAR-style main icon toolbar.
    pub fn toolbar_bg(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0x1b364d).into(), rgb(0x0d1c29).into()),
            ThemeMode::XpDaylight => (rgb(0xf7fbff).into(), rgb(0xd7e6f7).into()),
            ThemeMode::MdrTerminal => (rgb(0x0f2f3c).into(), rgb(0x06151c).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// Glossy 2000s vertical gradient for highlighted / active tabs, mode buttons & toolbar tiles.
    pub fn grad_active_pill(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgba(0x38ebd444).into(), rgba(0x12787a38).into()),
            ThemeMode::XpDaylight => (rgb(0xe8f4ff).into(), rgb(0xb4d9fb).into()),
            ThemeMode::MdrTerminal => (rgba(0x5ef8e044).into(), rgba(0x0f6e6638).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// Glossy primary teal CTA gradient (`Set Target`, `Add Selected`, `Sort FAT32`, `Close`).
    pub fn grad_teal(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0x5ef0dc).into(), rgb(0x19a998).into()),
            ThemeMode::XpDaylight => (rgb(0x1db8a8).into(), rgb(0x0a776d).into()),
            ThemeMode::MdrTerminal => (rgb(0x7effea).into(), rgb(0x28c7b0).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// Classic Windows XP glossy emerald green gradient (`Start` button).
    pub fn grad_green(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0x5eeea8).into(), rgb(0x1ca36a).into()),
            ThemeMode::XpDaylight => (rgb(0x32c46c).into(), rgb(0x128441).into()),
            ThemeMode::MdrTerminal => (rgb(0x74f9a4).into(), rgb(0x22b35e).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// Glossy warm amber-gold gradient (`Pause`, `Retry Failed`, `Overwrite`).
    pub fn grad_amber(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0xfdc448).into(), rgb(0xd47d07).into()),
            ThemeMode::XpDaylight => (rgb(0xf6b332).into(), rgb(0xc26804).into()),
            ThemeMode::MdrTerminal => (rgb(0xfed154).into(), rgb(0xd9870a).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// Glossy crimson gradient (`Stop`, `Permanently Delete`, `Erase & Format`).
    pub fn grad_red(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0xfb8585).into(), rgb(0xc93636).into()),
            ThemeMode::XpDaylight => (rgb(0xef5350).into(), rgb(0xb71c1c).into()),
            ThemeMode::MdrTerminal => (rgb(0xff8ca0).into(), rgb(0xc92c49).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// Glossy royal blue gradient (`Auto-Rename`).
    pub fn grad_blue(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0x6cd1ff).into(), rgb(0x168bc7).into()),
            ThemeMode::XpDaylight => (rgb(0x379df0).into(), rgb(0x0b63b8).into()),
            ThemeMode::MdrTerminal => (rgb(0x84c0ff).into(), rgb(0x2874d6).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }

    /// High-contrast glossy inverted selection bar for selected drives & highlighted rows.
    pub fn grad_selected_row(&self) -> Background {
        let (top, bot): (Hsla, Hsla) = match self.mode {
            ThemeMode::LumonDark => (rgb(0x4be6d1).into(), rgb(0x1db3a1).into()),
            ThemeMode::XpDaylight => (rgb(0x3082f6).into(), rgb(0x0d54be).into()),
            ThemeMode::MdrTerminal => (rgb(0x6ffae2).into(), rgb(0x27c9b0).into()),
        };
        linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        )
    }
}
