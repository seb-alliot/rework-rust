//! `PATCH /api/dashboard/guilds/{guild_id}/reputation/config`: what a thank-you
//! earns, and who may give one (`guild::reputation::settings::change`). Its
//! `tiers` are rows of `reputation_tier`, written by the route.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use crate::{
    common::format::is_discord_id,
    entities::reputation_config,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying, sent_in_camel_case},
};

const MOST_EMOJIS: usize = 10;
const LONGEST_EMOJI: usize = 8;
const MOST_EXCLUDED: usize = 25;

/// The numbers: the column, its limits, the text that names it when it is
/// refused.
const NUMBERS: [(&str, i64, i64, &str); 6] = [
    ("daily_limit", 1, 20, "api.reputation_daily_limit"),
    ("xp_per_rep", 0, 500, "api.reputation_xp"),
    ("coins_per_rep", 0, 10_000, "api.reputation_coins"),
    ("min_account_age_days", 0, 365, "api.reputation_account_age"),
    ("min_member_days", 0, 365, "api.reputation_member_age"),
    (
        "same_member_cooldown_days",
        0,
        30,
        "api.reputation_same_member",
    ),
];

#[form(
    schema = reputation_config,
    fields = [
        daily_limit, xp_per_rep, coins_per_rep, min_account_age_days, min_member_days,
        same_member_cooldown_days, excluded_role_ids, excluded_channel_ids, reaction_enabled,
        reaction_emojis, announce_channel_id
    ]
)]
pub struct ReputationSettings;

impl ReputationSettings {
    pub const NAME: &'static str = "reputation";

    /// The identifiers of a list, each once.
    fn clean_excluded(&mut self, name: &str, named: &str) -> bool {
        let named = t(named).into_owned();
        let Some(mut ids) = self
            .cleaned::<Vec<String>>(name)
            .filter(|ids| ids.iter().all(|id| is_discord_id(id)))
        else {
            let why = tf("api.reputation_ids_invalid", &[&named]);
            return refuse_saying(&mut self.form, name, why);
        };
        let mut known = HashSet::new();
        ids.retain(|id| known.insert(id.clone()));
        if ids.len() > MOST_EXCLUDED {
            let most = MOST_EXCLUDED.to_string();
            let why = tf("api.reputation_ids_too_many", &[&named, &most]);
            return refuse_saying(&mut self.form, name, why);
        }
        self.add_value(name, &json!(ids).to_string());
        true
    }

    fn clean_emojis(&mut self, name: &str) -> bool {
        let Some(sent) = self.cleaned::<Vec<String>>(name) else {
            return refuse(&mut self.form, name, "api.reputation_emojis_not_list");
        };
        let mut known = HashSet::new();
        let keys: Vec<&str> = sent
            .iter()
            .map(|emoji| emoji_key(emoji))
            .filter(|key| !key.is_empty() && known.insert(*key))
            .collect();
        if keys
            .iter()
            .any(|key| !is_discord_id(key) && key.chars().count() > LONGEST_EMOJI)
        {
            return refuse(&mut self.form, name, "api.reputation_emoji_invalid");
        }
        if keys.len() > MOST_EMOJIS {
            let why = tf("api.reputation_emojis_too_many", &[MOST_EMOJIS]);
            return refuse_saying(&mut self.form, name, why);
        }
        self.add_value(name, &json!(keys).to_string());
        true
    }
}

/// An emoji as the bot recognises it: the identifier of a server's own, else
/// the character itself.
fn emoji_key(sent: &str) -> &str {
    let sent = sent.trim();
    let own = || {
        let inside = sent.strip_prefix('<').unwrap_or(sent);
        let inside = inside.strip_suffix('>').unwrap_or(inside);
        let named = inside.strip_prefix('a').unwrap_or(inside);
        let (name, id) = named.strip_prefix(':')?.split_once(':')?;
        let is_id = (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
        let is_name = !name.is_empty() && !name.contains(char::is_whitespace);
        (is_name && is_id).then_some(id)
    };
    own().unwrap_or(sent)
}

#[async_trait]
impl RuniqueForm for ReputationSettings {
    fn customize(form: &mut Forms) {
        for (name, least, most, named) in NUMBERS {
            let named = t(named).into_owned();
            let why = tf(
                "api.reputation_number_invalid",
                &[&named, &least.to_string(), &most.to_string()],
            );
            let mut number = NumericField::integer(name)
                .min_i64(least, &why)
                .max_i64(most, &why);
            number.set_required(true, Some(why.as_str()));
            form.field(&number);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        // Emptied, a list or the channel is taken away.
        if self.form.fields()[name].value().is_empty() {
            return true;
        }
        match name {
            "excluded_role_ids" => self.clean_excluded(name, "api.reputation_excluded_roles"),
            "excluded_channel_ids" => self.clean_excluded(name, "api.reputation_excluded_channels"),
            "reaction_emojis" => self.clean_emojis(name),
            "announce_channel_id" => {
                let channel = self.cleaned::<String>(name).unwrap_or_default();
                is_discord_id(&channel)
                    || refuse(&mut self.form, name, "api.reputation_channel_invalid")
            }
            _ => true,
        }
    }
}
