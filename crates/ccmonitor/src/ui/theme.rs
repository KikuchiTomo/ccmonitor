use ccmon_core::model::SessionStatus;
use ratatui::style::{Color, Modifier, Style};

pub struct Theme {
    pub fg: Color,
    pub dim: Color,
    pub working: Color,
    pub awaiting: Color,
    pub idle: Color,
    pub unknown: Color,
    pub accent: Color,
    pub bg_selected: Color,
    pub icon_tmux: Color,
    pub icon_folder: Color,
    pub icon_clock: Color,
    pub icon_branch: Color,
}

impl Theme {
    pub fn for_name(name: &str) -> Self {
        match name {
            "tokyonight" => Self {
                fg: Color::Rgb(0xc0, 0xca, 0xf5),
                dim: Color::Rgb(0x56, 0x5f, 0x89),
                working: Color::Rgb(0x9e, 0xce, 0x6a),
                awaiting: Color::Rgb(0xe0, 0xaf, 0x68),
                idle: Color::Rgb(0x7a, 0xa2, 0xf7),
                unknown: Color::Rgb(0x56, 0x5f, 0x89),
                accent: Color::Rgb(0xbb, 0x9a, 0xf7),
                bg_selected: Color::Rgb(0x29, 0x2e, 0x42),
                icon_tmux: Color::Rgb(0x7d, 0xcf, 0xff),
                icon_folder: Color::Rgb(0xe0, 0xaf, 0x68),
                icon_clock: Color::Rgb(0x7d, 0xcf, 0xff),
                icon_branch: Color::Rgb(0x9e, 0xce, 0x6a),
            },
            "catppuccin" => Self {
                fg: Color::Rgb(0xcd, 0xd6, 0xf4),
                dim: Color::Rgb(0x6c, 0x70, 0x86),
                working: Color::Rgb(0xa6, 0xe3, 0xa1),
                awaiting: Color::Rgb(0xfa, 0xb3, 0x87),
                idle: Color::Rgb(0x89, 0xb4, 0xfa),
                unknown: Color::Rgb(0x6c, 0x70, 0x86),
                accent: Color::Rgb(0xcb, 0xa6, 0xf7),
                bg_selected: Color::Rgb(0x31, 0x32, 0x44),
                icon_tmux: Color::Rgb(0x89, 0xdc, 0xeb),
                icon_folder: Color::Rgb(0xf9, 0xe2, 0xaf),
                icon_clock: Color::Rgb(0x89, 0xdc, 0xeb),
                icon_branch: Color::Rgb(0xa6, 0xe3, 0xa1),
            },
            _ => Self {
                fg: Color::White,
                dim: Color::Gray,
                working: Color::LightGreen,
                awaiting: Color::LightYellow,
                idle: Color::LightCyan,
                unknown: Color::Gray,
                accent: Color::LightMagenta,
                bg_selected: Color::Indexed(236),
                icon_tmux: Color::LightCyan,
                icon_folder: Color::LightYellow,
                icon_clock: Color::Cyan,
                icon_branch: Color::LightGreen,
            },
        }
    }

    pub fn fg_default(&self) -> Style {
        Style::default().fg(self.fg).add_modifier(Modifier::BOLD)
    }

    pub fn dim(&self) -> Style {
        Style::default().fg(self.dim)
    }

    pub fn accent(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn meta(&self) -> Style {
        Style::default().fg(self.fg)
    }

    pub fn tmux_icon(&self) -> Style {
        Style::default()
            .fg(self.icon_tmux)
            .add_modifier(Modifier::BOLD)
    }

    pub fn folder_icon(&self) -> Style {
        Style::default()
            .fg(self.icon_folder)
            .add_modifier(Modifier::BOLD)
    }

    pub fn clock_icon(&self) -> Style {
        Style::default().fg(self.icon_clock)
    }

    pub fn branch_icon(&self, linked: bool) -> Style {
        let s = Style::default().fg(self.icon_branch);
        if linked {
            s.add_modifier(Modifier::BOLD)
        } else {
            s
        }
    }

    pub fn selected(&self) -> Style {
        Style::default().bg(self.bg_selected)
    }

    pub fn status(&self, s: SessionStatus) -> Style {
        let c = match s {
            SessionStatus::Working => self.working,
            SessionStatus::AwaitingInput => self.awaiting,
            SessionStatus::Idle => self.idle,
            SessionStatus::Unknown => self.unknown,
        };
        Style::default().fg(c).add_modifier(Modifier::BOLD)
    }
}
