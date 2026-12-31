//! The settings a member keeps for all the channels they will open.
mod kept;
mod write_questions;

use runique::{
    prelude::{
        HashSet,
        serde_json::{Value, json},
    },
    translation::Lang,
};

pub use self::{
    kept::{forget, read, save},
    write_questions::{ask_about, not_asked_about},
};
use crate::{
    generators::MOST_SEATS,
    rights::{ChannelRules, Visibility},
    writing::WriteMode,
};
use base_discord::requests::messages::Embed;
use base_writing::{
    bot_texts::said,
    sent_values::{cut_text, length},
};

const LONGEST_NAME: usize = 100;
/// The longest identifier taken: some saved ones have no more to them than digits.
const LONGEST_ID: usize = 25;
/// Discord takes no more in a field of an embed.
const LONGEST_FIELD: usize = 1024;
const NOTHING: &str = "—";
/// The colour of an embed without one of its own.
const BLURPLE: u32 = 0x58_65F2;

#[derive(Clone)]
pub struct OwnSettings {
    pub name: Option<String>,
    /// 0 for any number.
    pub seats: u32,
    pub is_locked: bool,
    pub visibility: Visibility,
    pub banned: Vec<String>,
    pub trusted: Vec<String>,
    /// `None` when the category decides who writes.
    pub write_mode: Option<WriteMode>,
}

/// Each once.
fn ids(saved: Option<&Value>) -> Vec<String> {
    let saved = saved.and_then(Value::as_array).into_iter().flatten();
    let is_id = |id: &&str| {
        (1..=LONGEST_ID).contains(&id.len()) && id.bytes().all(|letter| letter.is_ascii_digit())
    };
    let mut seen = HashSet::new();
    let ids = saved.filter_map(Value::as_str).filter(is_id);
    ids.filter(|id| seen.insert(*id))
        .map(str::to_string)
        .collect()
}

fn mentions(ids: &[String]) -> String {
    if ids.is_empty() {
        return NOTHING.to_string();
    }
    let mentions: Vec<String> = ids.iter().map(|id| format!("<@{id}>")).collect();
    cut_text(&mentions.join(" "), LONGEST_FIELD).to_string()
}

impl OwnSettings {
    /// As the database keeps them: what is wrong in them is as if it had never been set.
    fn of(saved: &Value) -> Option<Self> {
        let saved = saved.as_object()?;
        let name = saved.get("nom").and_then(Value::as_str);
        let name = name.filter(|name| !name.trim().is_empty() && length(name) <= LONGEST_NAME);
        let seats = saved.get("limite").and_then(Value::as_f64);
        let is_kept =
            |seats: &f64| seats.fract() == 0.0 && (0.0..=f64::from(MOST_SEATS)).contains(seats);
        let text = |name: &str| saved.get(name).and_then(Value::as_str);
        let banned = ids(saved.get("bloques"));
        let mut trusted = ids(saved.get("autorises"));
        trusted.retain(|id| !banned.contains(id));
        Some(Self {
            name: name.map(str::to_string),
            seats: seats.filter(is_kept).map_or(0, |seats| seats as u32),
            is_locked: saved.get("verrouille") == Some(&Value::Bool(true)),
            visibility: text("visibilite")
                .and_then(Visibility::named)
                .unwrap_or_default(),
            banned,
            trusted,
            write_mode: text("modeEcriture").and_then(WriteMode::named),
        })
    }

    fn to_json(&self) -> Value {
        json!({
            "nom": self.name,
            "limite": self.seats,
            "verrouille": self.is_locked,
            "visibilite": self.visibility.name(),
            "bloques": self.banned,
            "autorises": self.trusted,
            "modeEcriture": self.write_mode.map(WriteMode::name),
        })
    }

    /// Those of a channel as it is now. Some of the trusted may be of the staff, let in to
    /// keep an eye on it rather than by the owner: they are the caller's to leave out.
    pub fn of_channel(
        name: &str,
        seats: u32,
        rules: &ChannelRules,
        owner_id: &str,
        visibility: Visibility,
        write_mode: WriteMode,
    ) -> Self {
        let mut banned = rules.banned();
        banned.retain(|id| id != owner_id);
        Self {
            name: Some(name.to_string()),
            seats,
            is_locked: rules.is_locked(),
            visibility,
            banned,
            trusted: rules.trusted(owner_id),
            write_mode: Some(write_mode),
        }
    }

    /// What was saved, shown to the member.
    pub fn recap(&self, lang: Lang) -> Embed {
        let label = |which: &str| said(lang, &format!("panel_tempvoice_saved_recap_{which}"));
        let access = if self.is_locked {
            "panel_tempvoice_state_locked"
        } else {
            "panel_tempvoice_state_open"
        };
        let seats = if self.seats > 0 {
            self.seats.to_string()
        } else {
            label("unlimited")
        };
        let nothing = || NOTHING.to_string();
        let mode = self.write_mode.map(|mode| mode.label(lang));
        let fields = [
            ("name", self.name.clone().unwrap_or_else(nothing)),
            ("limit", seats),
            ("access", said(lang, access)),
            ("visibility", self.visibility.label(lang)),
            ("blocked", mentions(&self.banned)),
            ("trusted", mentions(&self.trusted)),
            ("chat", mode.unwrap_or_else(nothing)),
        ];
        Embed {
            title: label("title"),
            color: BLURPLE,
            fields: fields
                .into_iter()
                .map(|(which, value)| (label(which), value, true))
                .collect(),
            ..Embed::default()
        }
    }
}
