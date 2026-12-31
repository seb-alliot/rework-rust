//! A screen of the Tower while it is laid out, never longer than Discord takes.
use base_discord::requests::{
    attached_files::AttachedFile,
    messages::components::{Accessory, Button, Component, Text},
};
use base_writing::sent_values::length;
use discord_game_screens::{GameText, View};

/// All the texts of a message together, whatever they are in.
const LONGEST_MESSAGE: usize = 4_000;
/// Kept for the note an action leaves under the screen.
const KEPT_FOR_NOTE: usize = 410;
const LONGEST_SECTION: usize = 500;

pub struct Sheet {
    color: u32,
    parts: Vec<Component>,
    /// What may still be written.
    room: usize,
    picture: Option<AttachedFile>,
}

impl Sheet {
    pub const fn new(color: u32) -> Self {
        Self {
            color,
            parts: Vec::new(),
            room: LONGEST_MESSAGE - KEPT_FOR_NOTE,
            picture: None,
        }
    }

    /// Writes as much as there is room for: Discord refuses an empty text as it does a
    /// message too long.
    pub fn text(&mut self, text: &str) {
        if let Some(text) = self.fitted(text, LONGEST_MESSAGE) {
            self.parts.push(Component::text(text));
        }
    }

    /// The same, one line under the other.
    pub fn lines(&mut self, lines: &[String]) {
        self.text(&lines.join("\n"));
    }

    /// A text beside its button.
    pub fn section(&mut self, text: &str, button: Button) {
        if let Some(text) = self.fitted(text, LONGEST_SECTION) {
            let texts = vec![Text::new(text)];
            let section = Component::section(texts, Accessory::Button(button));
            self.parts.push(section);
        }
    }

    pub fn separator(&mut self) {
        self.parts.push(Component::separator(true));
    }

    /// `false` without any picture: the screen may then say it in words.
    pub fn picture(&mut self, picture: Option<AttachedFile>) -> bool {
        let Some(picture) = picture else {
            return false;
        };
        let address = format!("attachment://{}", picture.name);
        self.parts.push(Component::gallery([address]));
        self.picture = Some(picture);
        true
    }

    pub fn into_view(self, rows: Vec<Component>) -> View {
        View::of_parts(self.color, self.parts)
            .with_picture(self.picture)
            .with_rows(rows)
    }

    fn fitted(&mut self, text: &str, longest: usize) -> Option<String> {
        /// Under this, what is left only holds the dots of a cut.
        const LEAST: usize = 20;

        let most = Ord::min(longest, self.room);
        if text.is_empty() || (most < LEAST && length(text) > most) {
            return None;
        }
        let text = text.shortened(most);
        self.room -= length(&text);
        Some(text)
    }
}
