//! A title players wear: `/rpg/titles/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/titles`
//! (`guild::economy::title_changes::save_title`).
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use crate::formulaires::{bad_request, general::role_playing::KEPT, wrong_saying};
use base::common::web::{
    response::Failure,
    sent_values::{clamped, cut_text, length, text},
};
use entities_games::rpg_title::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Json, Number, Words},
    describe,
};

/// What fits above the portrait of the card.
const LONGEST_NAME: usize = 24;
const LONGEST_DESCRIPTION: usize = 200;
const USUAL_COLOR: &str = "#fbbf24";
const MOST_STAT: i32 = 1_000;
const MOST_HEALTH: i32 = 10_000;
/// In percentage points.
const MOST_CRITICAL: i32 = 25;

#[form(
    schema = rpg_title,
    fields = [
        name, description, color, attack_bonus, defense_bonus, speed_bonus, health_bonus, crit_bonus
    ]
)]
pub struct Title;

impl PageForm for Title {
    const NAME: &'static str = "title_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("name", Words),
        ("color", Words),
        ("description", Words),
        ("attackBonus", Number),
        ("defenseBonus", Number),
        ("speedBonus", Number),
        ("healthBonus", Number),
        ("critBonus", Number),
    ];
}

impl RuniqueForm for Title {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

impl Title {
    /// What `sent` says of a title.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let field = |name: &str| sent.get(name);
        let name = text(field("name"));
        if name.is_empty() {
            return Err(bad_request("api.game_title_name_missing"));
        }
        if length(name) > LONGEST_NAME {
            let why = tf("api.game_title_name_too_long", &[LONGEST_NAME]);
            return Err(wrong_saying(&why));
        }
        let color = Some(text(field("color"))).filter(|color| is_color(color));
        Ok(ActiveModel {
            name: Set(name.to_string()),
            description: Set(cut_text(text(field("description")), LONGEST_DESCRIPTION).to_string()),
            color: Set(color.unwrap_or(USUAL_COLOR).to_ascii_lowercase()),
            attack_bonus: Set(clamped(field("attackBonus"), 0..=MOST_STAT, 0)),
            defense_bonus: Set(clamped(field("defenseBonus"), 0..=MOST_STAT, 0)),
            speed_bonus: Set(clamped(field("speedBonus"), 0..=MOST_STAT, 0)),
            health_bonus: Set(clamped(field("healthBonus"), 0..=MOST_HEALTH, 0)),
            crit_bonus: Set(clamped(field("critBonus"), 0..=MOST_CRITICAL, 0)),
            ..Default::default()
        })
    }
}
