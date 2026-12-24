//! `POST /api/dashboard/guilds/{guild_id}/economy/titles`: a title players wear
//! (`guild::economy::title_changes::write`).
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::{cut, length},
    entities::rpg_title,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const LONGEST_NAME: usize = 24;
const LONGEST_DESCRIPTION: usize = 200;
const USUAL_COLOR: &str = "#fbbf24";
const NUMBERS: [Number; 5] = [
    ("attack_bonus", 0, 1_000, 0),
    ("defense_bonus", 0, 1_000, 0),
    ("speed_bonus", 0, 1_000, 0),
    ("health_bonus", 0, 10_000, 0),
    // In percentage points.
    ("crit_bonus", 0, 25, 0),
];

static HEX_COLOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^#[0-9A-Fa-f]{6}$").expect("the pattern is valid"));

#[form(
    schema = rpg_title,
    fields = [
        name, description, color, attack_bonus, defense_bonus, speed_bonus, health_bonus,
        crit_bonus
    ]
)]
pub struct Title;

impl Title {
    pub const NAME: &'static str = "title";
}

#[async_trait]
impl RuniqueForm for Title {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        start_numbers(form, &NUMBERS);
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(&t("api.game_title_name_missing")));
        }
        for name in ["description", "color"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        match name {
            "name" if length(&sent) > LONGEST_NAME => {
                let why = tf("api.game_title_name_too_long", &[LONGEST_NAME]);
                return refuse_saying(self.forms_mut(), name, why);
            }
            "description" => {
                self.add_value(name, cut(&sent, LONGEST_DESCRIPTION));
            }
            "color" => {
                let is_color = HEX_COLOR.is_match(&sent);
                let color = if is_color { sent.as_str() } else { USUAL_COLOR };
                self.add_value(name, &color.to_ascii_lowercase());
            }
            _ => {}
        }
        true
    }
}
