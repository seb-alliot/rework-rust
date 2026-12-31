//! What a thank-you earns, and who may give one: `POST /dashboard/{guild_id}/reputation/rules`.
//! `PATCH /api/dashboard/guilds/{guild_id}/reputation/config` takes these settings with
//! those of `TierEditor`; `guild::reputation::settings::change` writes both.
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::Value, *},
    translation::{t, tf},
};

use base_web::response::Failure;
use base_writing::{format::is_discord_id, sent_values::whole_in};
use entities_progression::reputation_config::{self, ActiveModel};
use form_shared::{
    once_each,
    page_form::{
        Field, PageForm,
        Sent::{NumberIfAny, Several, Toggle},
        describe,
    },
};

const MOST_EMOJIS: usize = 10;
const LONGEST_EMOJI: usize = 8;
const MOST_EXCLUDED: usize = 25;

type WriteNumber = fn(&mut ActiveModel, i32);

/// The numbers: the field, its limits, the text that names it when it is
/// refused, and its column.
static NUMBERS: [(&str, RangeInclusive<i32>, &str, WriteNumber); 6] = [
    (
        "dailyLimit",
        1..=20,
        "api.reputation_daily_limit",
        |row, value| {
            row.daily_limit = Set(value);
        },
    ),
    ("xpPerRep", 0..=500, "api.reputation_xp", |row, value| {
        row.xp_per_rep = Set(value);
    }),
    (
        "coinsPerRep",
        0..=10_000,
        "api.reputation_coins",
        |row, value| {
            row.coins_per_rep = Set(value);
        },
    ),
    (
        "minAccountAgeDays",
        0..=365,
        "api.reputation_account_age",
        |row, value| {
            row.min_account_age_days = Set(value);
        },
    ),
    (
        "minMemberDays",
        0..=365,
        "api.reputation_member_age",
        |row, value| {
            row.min_member_days = Set(value);
        },
    ),
    (
        "sameMemberCooldownDays",
        0..=30,
        "api.reputation_same_member",
        |row, value| {
            row.same_member_cooldown_days = Set(value);
        },
    ),
];

#[form(
    schema = reputation_config,
    fields = [
        daily_limit, min_account_age_days, min_member_days, same_member_cooldown_days,
        xp_per_rep, coins_per_rep, reaction_enabled
    ]
)]
pub struct ReputationSettings;

impl PageForm for ReputationSettings {
    const NAME: &'static str = "thanks_rules";
    const FIELDS: &'static [Field] = &[
        ("dailyLimit", NumberIfAny),
        ("minAccountAgeDays", NumberIfAny),
        ("minMemberDays", NumberIfAny),
        ("sameMemberCooldownDays", NumberIfAny),
        ("xpPerRep", NumberIfAny),
        ("coinsPerRep", NumberIfAny),
        ("reactionEnabled", Toggle),
        ("excludedRoleIds", Several),
        ("excludedChannelIds", Several),
        ("reactionEmojis", Several),
    ];
}

impl RuniqueForm for ReputationSettings {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// The identifiers of a list, each once.
fn excluded(sent: &Value, named: &str) -> Result<Vec<String>, Failure> {
    let named = t(named).into_owned();
    let ids = sent.as_array().and_then(|sent| {
        sent.iter()
            .map(|id| id.as_str().filter(|id| is_discord_id(id)))
            .collect::<Option<Vec<&str>>>()
    });
    let ids =
        ids.ok_or_else(|| Failure::wrong_saying(&tf("api.reputation_ids_invalid", &[&named])))?;
    let ids = once_each(ids.into_iter().map(str::to_string));
    if ids.len() > MOST_EXCLUDED {
        let most = MOST_EXCLUDED.to_string();
        return Err(Failure::wrong_saying(&tf(
            "api.reputation_ids_too_many",
            &[&named, &most],
        )));
    }
    Ok(ids)
}

/// An emoji as the bot recognises it: the identifier of a server's own, else
/// the character itself.
pub fn emoji_key(sent: &str) -> &str {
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

fn emojis(sent: &Value) -> Result<Vec<String>, Failure> {
    let sent = sent.as_array().and_then(|sent| {
        sent.iter()
            .map(Value::as_str)
            .collect::<Option<Vec<&str>>>()
    });
    let sent = sent.ok_or_else(|| Failure::wrong("api.reputation_emojis_not_list"))?;
    let keys = sent
        .into_iter()
        .map(emoji_key)
        .filter(|key| !key.is_empty());
    let keys = once_each(keys.map(str::to_string));
    if keys
        .iter()
        .any(|key| !is_discord_id(key) && key.chars().count() > LONGEST_EMOJI)
    {
        return Err(Failure::wrong("api.reputation_emoji_invalid"));
    }
    if keys.len() > MOST_EMOJIS {
        let most = MOST_EMOJIS.to_string();
        return Err(Failure::wrong_saying(&tf(
            "api.reputation_emojis_too_many",
            &[&most],
        )));
    }
    Ok(keys)
}

impl ReputationSettings {
    /// What `sent` changes in these settings.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let mut row = ActiveModel {
            ..Default::default()
        };
        for (field, limits, named, write) in &NUMBERS {
            let Some(number) = sent.get(field) else {
                continue;
            };
            let Some(value) = whole_in(number, limits) else {
                let (least, most) = (limits.start().to_string(), limits.end().to_string());
                let named = t(named).into_owned();
                let why = tf("api.reputation_number_invalid", &[&named, &least, &most]);
                return Err(Failure::wrong_saying(&why));
            };
            write(&mut row, value);
        }
        if let Some(ids) = sent.get("excludedRoleIds") {
            let ids = excluded(ids, "api.reputation_excluded_roles")?;
            row.excluded_role_ids = Set(Some(ids));
        }
        if let Some(ids) = sent.get("excludedChannelIds") {
            let ids = excluded(ids, "api.reputation_excluded_channels")?;
            row.excluded_channel_ids = Set(Some(ids));
        }
        if let Some(is_on) = sent.get("reactionEnabled") {
            let is_on = is_on.as_bool();
            let is_on = is_on.ok_or_else(|| Failure::wrong("api.reputation_reaction_invalid"))?;
            row.reaction_enabled = Set(is_on);
        }
        if let Some(sent) = sent.get("reactionEmojis") {
            row.reaction_emojis = Set(Some(emojis(sent)?));
        }
        Ok(row)
    }
}
