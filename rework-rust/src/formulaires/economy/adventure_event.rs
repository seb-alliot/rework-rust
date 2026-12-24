//! `POST /api/dashboard/guilds/{guild_id}/economy/events`: something that
//! happens on an adventure (`guild::economy::adventure_changes::write`).
//! `choices` goes as JSON.
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use crate::{
    common::sent_values::{cut, length, number, text},
    entities::rpg_adventure_event,
    formulaires::shared::{leave_labels_to_page, refuse_saying},
};

const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 1000;
const MOST_CHOICES: usize = 5;
const LONGEST_CHOICE: usize = 80;
const LONGEST_EMOJI: usize = 64;

/// What a choice does: its field, its limits, and how a refusal calls it.
const EFFECTS: [(&str, RangeInclusive<i32>, &str); 4] = [
    ("hpEffect", -1_000..=1_000, "api.adventure_choice_health"),
    (
        "coinEffect",
        -100_000..=100_000,
        "api.adventure_choice_coins",
    ),
    ("xpEffect", 0..=100_000, "api.adventure_choice_xp"),
    ("minLevel", 0..=1_000, "api.adventure_choice_level"),
];

#[form(schema = rpg_adventure_event, fields = [title, description, emoji, choices])]
pub struct AdventureEvent;

impl AdventureEvent {
    pub const NAME: &'static str = "event";
}

/// An effect of the choice at `place`: none when it wasn't filled in.
fn effect(
    sent: Option<&Value>,
    limits: &RangeInclusive<i32>,
    place: usize,
    named: &str,
) -> Result<i32, String> {
    let Some(sent) = sent else {
        return Ok(0);
    };
    let label = tf(named, &[place]);
    let Some(number) = number(Some(sent)) else {
        return Err(tf("api.adventure_number_expected", &[&label]));
    };
    let whole = number.trunc();
    let (least, most) = (*limits.start(), *limits.end());
    if whole < f64::from(least) || whole > f64::from(most) {
        return Err(tf(
            "api.adventure_number_out_of_range",
            &[label, least.to_string(), most.to_string()],
        ));
    }
    Ok(whole as i32)
}

fn choices_in(sent: &Value) -> Result<Value, String> {
    let Some(sent) = sent.as_array().filter(|choices| !choices.is_empty()) else {
        return Err(t("api.adventure_choice_missing").into_owned());
    };
    if sent.len() > MOST_CHOICES {
        return Err(tf("api.adventure_too_many_choices", &[MOST_CHOICES]));
    }
    let mut choices = Vec::with_capacity(sent.len());
    for (place, choice) in (1..).zip(sent) {
        let label = text(choice.get("text"));
        if label.is_empty() || length(label) > LONGEST_CHOICE {
            let why = "api.adventure_choice_text_length";
            return Err(tf(why, &[place, LONGEST_CHOICE]));
        }
        let title_id = Some(text(choice.get("titleId"))).filter(|id| !id.is_empty());
        let mut kept = json!({ "text": label, "titleId": title_id });
        for (field, limits, named) in &EFFECTS {
            kept[*field] = json!(effect(choice.get(*field), limits, place, named)?);
        }
        choices.push(kept);
    }
    Ok(Value::Array(choices))
}

#[async_trait]
impl RuniqueForm for AdventureEvent {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        // The texts of `clean_field` say what an empty one lacks.
        for name in ["title", "description", "emoji", "choices"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let (longest, why) = match name {
            "title" => (LONGEST_TITLE, "api.adventure_title_length"),
            "description" => (LONGEST_DESCRIPTION, "api.adventure_description_length"),
            "emoji" => {
                let sent = self.cleaned::<String>(name);
                let emoji = sent.as_deref().unwrap_or("🌲");
                self.add_value(name, cut(emoji, LONGEST_EMOJI));
                return true;
            }
            "choices" => {
                let sent = self.cleaned::<Value>(name).unwrap_or_default();
                return match choices_in(&sent) {
                    Ok(choices) => {
                        self.add_value(name, &choices.to_string());
                        true
                    }
                    Err(why) => refuse_saying(self.forms_mut(), name, why),
                };
            }
            _ => return true,
        };
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        if (1..=longest).contains(&length(&sent)) {
            return true;
        }
        refuse_saying(self.forms_mut(), name, tf(why, &[longest]))
    }
}
