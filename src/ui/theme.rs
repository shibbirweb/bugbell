use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Pixels, Window, px, rgb};

pub const SPACE_S: Pixels = px(8.);
pub const SPACE_M: Pixels = px(12.);
pub const SPACE_L: Pixels = px(16.);
pub const SPACE_XL: Pixels = px(20.);

/// Loads the light or dark theme that matches the system, with Bugbell's colours on top.
pub fn follow_system(window: &Window, cx: &mut App) {
    apply(window.appearance().into(), cx);
}

/// The accent is the logo's gold, not its red, so the primary button never reads as an error or a deletion.
/// Windows paint `sidebar` behind `group_box` cards.
pub fn apply(theme_mode: ThemeMode, cx: &mut App) {
    Theme::change(theme_mode, None, cx);
    Theme::update(cx, |theme| {
        theme.font_size = px(15.);
        theme.mono_font_size = px(12.5);
        theme.radius = px(6.);
        theme.radius_lg = px(10.);

        let gold = color(0xF5B83D);
        let navy = color(0x1F2430);
        theme.primary = gold;
        theme.primary_hover = color(0xF7C35C);
        theme.primary_active = color(0xE5A62A);
        theme.primary_foreground = navy;
        theme.button_primary = theme.primary;
        theme.button_primary_hover = theme.primary_hover;
        theme.button_primary_active = theme.primary_active;
        theme.button_primary_foreground = navy;

        if theme_mode.is_dark() {
            theme.background = color(0x171B24);
            theme.foreground = color(0xE8EAF0);
            theme.muted_foreground = color(0x9CA3B4);
            theme.sidebar = color(0x171B24);
            theme.group_box = navy;
            theme.popover = color(0x262C3A);
            theme.border = color(0x323949);
            theme.input = color(0x444D61);
            theme.ring = gold;
            theme.button = color(0x2A3142);
            theme.button_hover = color(0x343C50);
            theme.button_active = color(0x3D465C);
            theme.accent = color(0x343C50);
            theme.list_hover = color(0x343C50);
            theme.list_active = color(0x343C50);
            theme.switch = color(0x444D61);
            theme.switch_thumb = color(0xFFFFFF);
            theme.danger = color(0xFF8589);
            theme.success = color(0x4CC38A);
            theme.warning = gold;
        } else {
            theme.background = color(0xFFFFFF);
            theme.foreground = navy;
            theme.muted_foreground = color(0x5F6675);
            theme.sidebar = color(0xF4F5F7);
            theme.group_box = color(0xFFFFFF);
            theme.border = color(0xE1E4EA);
            theme.input = color(0xC9CED8);
            theme.ring = color(0xB97A0E);
            theme.danger = color(0xC62A2F);
            theme.success = color(0x18794E);
            theme.warning = color(0x9A5B00);
            theme.info = color(0x0E667A);
        }
    });
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}
