use ccmon_core::model::SessionStatus;

pub struct Icons {
    pub working: &'static str,
    pub awaiting: &'static str,
    pub idle: &'static str,
    pub unknown: &'static str,
    pub git: &'static str,
    pub sessions: &'static str,
    /// Spinner frames cycled through while a session is Working.
    pub spinner: &'static [&'static str],
}

pub const NERD: Icons = Icons {
    working: "\u{F4DB}",
    awaiting: "\u{F0A9F}",
    idle: "\u{F04B2}",
    unknown: "\u{F128}",
    git: "\u{F02A2}",
    sessions: "\u{F0966}",
    spinner: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
};

pub const ASCII: Icons = Icons {
    working: ">",
    awaiting: "!",
    idle: ".",
    unknown: "?",
    git: "G",
    sessions: "#",
    spinner: &["|", "/", "-", "\\"],
};

impl Icons {
    /// Picks the right glyph for `s`. When Working, cycles through the spinner
    /// frames using `frame`. When AwaitingInput, blinks between the bell glyph
    /// and a space so the row visually flashes.
    pub fn status_frame(&self, s: SessionStatus, frame: u64) -> &'static str {
        match s {
            SessionStatus::Working => {
                let i = (frame as usize) % self.spinner.len();
                self.spinner[i]
            }
            SessionStatus::AwaitingInput => {
                if (frame / 4) % 2 == 0 {
                    self.awaiting
                } else {
                    " "
                }
            }
            SessionStatus::Idle => self.idle,
            SessionStatus::Unknown => self.unknown,
        }
    }
}

pub fn pick(ascii: bool) -> &'static Icons {
    if ascii {
        &ASCII
    } else {
        &NERD
    }
}
