//! `PATCH /api/dashboard/guilds/{guild_id}/economy/guilds/{rpg_guild_id}`: a
//! guild of players, changed by the staff
//! (`guild::economy::guild_changes::change`). The refusals are the bot's, in the
//! language of the server: the handler builds and validates the form inside
//! `with_lang`.
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::length,
    entities::rpg_guild,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying, sent_in_camel_case},
};

const SHORTEST_NAME: usize = 3;
const LONGEST_NAME: usize = 32;
const LONGEST_DESCRIPTION: usize = 300;
const LONGEST_EMOJI: usize = 16;
const RICHEST: i64 = 100_000_000;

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

impl PlayerGuild {
    /// `{rpg_guild_id}` of the address names the row to change.
    pub const NAME: &'static str = "rpg_guild";
}

#[async_trait]
impl RuniqueForm for PlayerGuild {
    fn customize(form: &mut Forms) {
        let why = t("bot.x5_rpgguildadm_treasury_range")
            .replace("{min}", "0")
            .replace("{max}", &RICHEST.to_string());
        form.field(
            &NumericField::integer("treasury")
                .min_i64(0, &why)
                .max_i64(RICHEST, &why),
        );
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Left empty, these stay as they are.
        for name in ["name", "emoji", "owner_id"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value().to_string();
        if sent.is_empty() {
            return true;
        }
        match name {
            "name" if !(SHORTEST_NAME..=LONGEST_NAME).contains(&length(&sent)) => {
                let why = t("bot.rpg_err_guild_name_length")
                    .replace("{min}", &SHORTEST_NAME.to_string())
                    .replace("{max}", &LONGEST_NAME.to_string());
                refuse_saying(self.forms_mut(), name, why)
            }
            "description" if length(&sent) > LONGEST_DESCRIPTION => {
                let why = t("bot.rpg_err_guild_description_length");
                let why = why.replace("{max}", &LONGEST_DESCRIPTION.to_string());
                refuse_saying(self.forms_mut(), name, why)
            }
            "emoji" => {
                let is_one = ONE_EMOJI.is_match(&sent)
                    && (sent.starts_with('<') || length(&sent) <= LONGEST_EMOJI);
                is_one || refuse(self.forms_mut(), name, "bot.rpg_err_guild_emoji")
            }
            _ => true,
        }
    }
}
