use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub border: Color,
    pub accent: Color,
    pub accent2: Color,
    pub buy: Color,
    pub sell: Color,
    pub panel_title: Style,
    pub footer: Style,
    pub dim: Style,
}

impl Theme {
    pub fn dark_modern() -> Self {
        // soft, modern dark palette (truecolor)
        let bg = Color::Rgb(12, 16, 24);
        let fg = Color::Rgb(222, 230, 250);
        let muted = Color::Rgb(128, 142, 170);
        let border = Color::Rgb(38, 50, 72);
        let accent = Color::Rgb(96, 200, 255);
        let accent2 = Color::Rgb(255, 140, 200);
        let buy = Color::Rgb(120, 240, 190);
        let sell = Color::Rgb(255, 120, 170);

        Self {
            bg,
            fg,
            muted,
            border,
            accent,
            accent2,
            buy,
            sell,
            panel_title: Style::default().fg(accent).add_modifier(Modifier::BOLD),
            footer: Style::default().fg(muted),
            dim: Style::default().fg(muted),
        }
    }
}
