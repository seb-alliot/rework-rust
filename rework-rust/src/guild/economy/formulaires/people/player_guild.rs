//! A guild its players founded, put right: `/rpg/guilds/{id}/save`, and
//! `PATCH /api/dashboard/guilds/{guild_id}/economy/guilds/{rpg_guild_id}`
//! (`guild::economy::guild_changes::change`). What isn't sent stays as it is.
use runique::prelude::{serde_json::Value, *};

use crate::formulaires::{BotRefusal, bad_request};
use base::common::web::{
    response::Failure,
    sent_values::{length, number, text},
};
use entities_games::rpg_guild::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, Words},
    describe,
};

const SHORTEST_NAME: usize = 3;
const LONGEST_NAME: usize = 32;
const LONGEST_DESCRIPTION: usize = 300;
const LONGEST_EMOJI: usize = 16;
const RICHEST: i32 = 100_000_000;

/// A server's own emoji, or a single pictogram with what completes it: a skin
/// tone, or others joined to it.
static ONE_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:<a?:[0-9A-Za-z_]{2,32}:[0-9]{17,20}>|\p{Extended_Pictographic}[\p{Grapheme_Extend}\p{Emoji_Modifier}]*(?:\x{200D}\p{Extended_Pictographic}[\p{Grapheme_Extend}\p{Emoji_Modifier}]*)*)$",
    )
    .expect("the pattern is valid")
});

#[form(schema = rpg_guild, fields = [name, description, emoji, treasury, owner_id])]
pub struct PlayerGuild;

impl PageForm for PlayerGuild {
    const NAME: &'static str = "player_guild_details";
    const FIELDS: &'static [Field] = &[
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("treasury", Number),
        ("ownerId", Words),
    ];
}

impl RuniqueForm for PlayerGuild {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// The route reads `sent` in this order: `check_texts`, `name_in`, whether another guild
/// has this name, `read_others`, then whether the leader is one of the members.
impl PlayerGuild {
    /// Read as empty, a `null` would erase the description.
    pub fn check_texts(sent: &Value) -> Result<(), Failure> {
        let is_wrong = |field| sent.get(field).is_some_and(|value| !value.is_string());
        if ["name", "description", "emoji"].into_iter().any(is_wrong) {
            return Err(bad_request("api.game_guild_text_expected"));
        }
        Ok(())
    }

    pub fn name_in(sent: &Value) -> Result<&str, BotRefusal> {
        let name = text(Some(sent));
        if (SHORTEST_NAME..=LONGEST_NAME).contains(&length(name)) {
            return Ok(name);
        }
        let (least, most) = (SHORTEST_NAME.to_string(), LONGEST_NAME.to_string());
        let limits = [("min", least.as_str()), ("max", most.as_str())];
        Err(BotRefusal::of("rpg_err_guild_name_length", &limits))
    }

    /// Puts in `row` the description, the emoji and the treasury that were sent.
    pub fn read_others(sent: &Value, row: &mut ActiveModel) -> Result<(), BotRefusal> {
        if let Some(description) = sent.get("description") {
            let description = text(Some(description));
            if length(description) > LONGEST_DESCRIPTION {
                let most = LONGEST_DESCRIPTION.to_string();
                let why = "rpg_err_guild_description_length";
                return Err(BotRefusal::of(why, &[("max", most.as_str())]));
            }
            row.description = Set((!description.is_empty()).then(|| description.to_string()));
        }
        let emoji = text(sent.get("emoji"));
        if !emoji.is_empty() {
            let is_one = ONE_EMOJI.is_match(emoji)
                && (emoji.starts_with('<') || length(emoji) <= LONGEST_EMOJI);
            if !is_one {
                return Err(BotRefusal::of("rpg_err_guild_emoji", &[]));
            }
            row.emoji = Set(emoji.to_string());
        }
        if let Some(treasury) = sent.get("treasury") {
            let treasury = number(Some(treasury))
                .filter(|coins| coins.fract() == 0.0 && (0.0..=f64::from(RICHEST)).contains(coins));
            let Some(treasury) = treasury else {
                let most = RICHEST.to_string();
                let limits = [("min", "0"), ("max", most.as_str())];
                return Err(BotRefusal::of("x5_rpgguildadm_treasury_range", &limits));
            };
            row.treasury = Set(treasury as i32);
        }
        Ok(())
    }
}
