//! `PATCH /reputation/config`: how many thanks a day, what they earn, who may
//! give them and the roles the points bring.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};
use sea_orm::TransactionTrait;

use super::{REPUTATION, overview::settings as shown};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::create_or_change, format::is_discord_id, request::JsonBody, response::Failure},
    discord::server::server,
    entities::{reputation_config as config, reputation_tier as tier},
    guild::{
        access::Own,
        features::sections::{self, Sections},
        journal,
        network::data_server,
    },
    routes::bot_rust::live_updates::{self, tell_pages},
};

const MOST_EMOJIS: usize = 10;
const LONGEST_EMOJI: usize = 8;
const MOST_EXCLUDED: usize = 25;
const MOST_TIERS: usize = 20;
const THRESHOLDS: RangeInclusive<i32> = 1..=100_000;

type WriteNumber = fn(&mut config::ActiveModel, i32);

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

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// A whole number within `limits`, sent as a number.
fn whole_in(sent: &Value, limits: &RangeInclusive<i32>) -> Option<i32> {
    let number = sent.as_f64().filter(|number| number.fract() == 0.0)?;
    let limits = f64::from(*limits.start())..=f64::from(*limits.end());
    limits.contains(&number).then_some(number as i32)
}

/// The identifiers of a list, each once.
fn excluded(sent: &Value, named: &str) -> Result<Vec<String>, Failure> {
    let named = t(named).into_owned();
    let ids = sent.as_array().and_then(|sent| {
        sent.iter()
            .map(|id| id.as_str().filter(|id| is_discord_id(id)))
            .collect::<Option<Vec<&str>>>()
    });
    let ids = ids.ok_or_else(|| wrong(&tf("api.reputation_ids_invalid", &[&named])))?;
    let ids = each_once(ids.into_iter().map(str::to_string));
    if ids.len() > MOST_EXCLUDED {
        let most = MOST_EXCLUDED.to_string();
        return Err(wrong(&tf("api.reputation_ids_too_many", &[&named, &most])));
    }
    Ok(ids)
}

fn each_once(texts: impl Iterator<Item = String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for text in texts {
        if !kept.contains(&text) {
            kept.push(text);
        }
    }
    kept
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

fn emojis(sent: &Value) -> Result<Vec<String>, Failure> {
    let sent = sent.as_array().and_then(|sent| {
        sent.iter()
            .map(Value::as_str)
            .collect::<Option<Vec<&str>>>()
    });
    let sent = sent.ok_or_else(|| wrong(&t("api.reputation_emojis_not_list")))?;
    let keys = sent
        .into_iter()
        .map(emoji_key)
        .filter(|key| !key.is_empty());
    let keys = each_once(keys.map(str::to_string));
    if keys
        .iter()
        .any(|key| !is_discord_id(key) && key.chars().count() > LONGEST_EMOJI)
    {
        return Err(wrong(&t("api.reputation_emoji_invalid")));
    }
    if keys.len() > MOST_EMOJIS {
        let most = MOST_EMOJIS.to_string();
        return Err(wrong(&tf("api.reputation_emojis_too_many", &[&most])));
    }
    Ok(keys)
}

/// The tiers sent, from the lowest: a threshold and the role it brings.
fn tiers_in(sent: &Value) -> Result<Vec<(i32, String)>, Failure> {
    let sent = sent
        .as_array()
        .ok_or_else(|| wrong(&t("api.reputation_tiers_not_list")))?;
    if sent.len() > MOST_TIERS {
        let most = MOST_TIERS.to_string();
        return Err(wrong(&tf("api.reputation_tiers_too_many", &[&most])));
    }
    let mut tiers: Vec<(i32, String)> = Vec::with_capacity(sent.len());
    for tier in sent {
        let Some(threshold) = tier
            .get("threshold")
            .and_then(|sent| whole_in(sent, &THRESHOLDS))
        else {
            let (least, most) = (THRESHOLDS.start().to_string(), THRESHOLDS.end().to_string());
            let why = tf("api.reputation_threshold_invalid", &[&least, &most]);
            return Err(wrong(&why));
        };
        let role_id = tier.get("roleId").and_then(Value::as_str);
        let role_id = role_id.map(str::trim).filter(|id| is_discord_id(id));
        let role_id = role_id.ok_or_else(|| wrong(&t("api.reputation_tier_without_role")))?;
        tiers.push((threshold, role_id.to_string()));
    }
    let thresholds: HashSet<i32> = tiers.iter().map(|(threshold, _)| *threshold).collect();
    if thresholds.len() < tiers.len() {
        return Err(wrong(&t("api.reputation_threshold_twice")));
    }
    let roles: HashSet<&str> = tiers.iter().map(|(_, role_id)| role_id.as_str()).collect();
    if roles.len() < tiers.len() {
        return Err(wrong(&t("api.reputation_role_twice")));
    }
    tiers.sort_by_key(|(threshold, _)| *threshold);
    Ok(tiers)
}

/// What the page sends: the columns to change, and the tiers when it names
/// them.
struct Sent {
    row: config::ActiveModel,
    emojis: Option<Vec<String>>,
    is_reaction_on: Option<bool>,
    tiers: Option<Vec<(i32, String)>>,
}

impl Sent {
    fn read(body: &Value) -> Result<Self, Failure> {
        if !body.is_object() {
            return Err(wrong(&t("api.payload_invalid")));
        }
        let mut row = config::ActiveModel {
            ..Default::default()
        };
        let mut is_empty = true;
        for (field, limits, named, write) in &NUMBERS {
            let Some(sent) = body.get(field) else {
                continue;
            };
            let Some(value) = whole_in(sent, limits) else {
                let (least, most) = (limits.start().to_string(), limits.end().to_string());
                let named = t(named).into_owned();
                let why = tf("api.reputation_number_invalid", &[&named, &least, &most]);
                return Err(wrong(&why));
            };
            write(&mut row, value);
            is_empty = false;
        }
        if let Some(sent) = body.get("excludedRoleIds") {
            let ids = excluded(sent, "api.reputation_excluded_roles")?;
            row.excluded_role_ids = Set(Some(ids));
            is_empty = false;
        }
        if let Some(sent) = body.get("excludedChannelIds") {
            let ids = excluded(sent, "api.reputation_excluded_channels")?;
            row.excluded_channel_ids = Set(Some(ids));
            is_empty = false;
        }
        let is_reaction_on = match body.get("reactionEnabled") {
            None => None,
            Some(Value::Bool(is_on)) => Some(*is_on),
            Some(_) => return Err(wrong(&t("api.reputation_reaction_invalid"))),
        };
        if let Some(is_on) = is_reaction_on {
            row.reaction_enabled = Set(is_on);
        }
        let emojis = body.get("reactionEmojis").map(emojis).transpose()?;
        if let Some(emojis) = &emojis {
            row.reaction_emojis = Set(Some(emojis.clone()));
        }
        if let Some(sent) = body.get("announceChannelId") {
            let channel_id = sent.as_str().map(str::trim).filter(|id| is_discord_id(id));
            if channel_id.is_none() && !sent.is_null() {
                return Err(wrong(&t("api.reputation_channel_invalid")));
            }
            row.announce_channel_id = Set(channel_id.map(str::to_string));
            is_empty = false;
        }
        let tiers = body.get("tiers").map(tiers_in).transpose()?;
        if is_empty && is_reaction_on.is_none() && emojis.is_none() && tiers.is_none() {
            return Err(wrong(&t("api.nothing_to_update")));
        }
        Ok(Self {
            row,
            emojis,
            is_reaction_on,
            tiers,
        })
    }
}

/// Refuses a tier whose role isn't on the server. `@everyone` has the
/// identifier of the server: giving it would change nothing. When Discord
/// doesn't answer, the roles are taken as they are.
async fn check_roles(guild_id: &str, tiers: &[(i32, String)]) -> Result<(), Failure> {
    let asked = server(guild_id).await.ok();
    let known = asked.as_deref().and_then(Option::as_ref);
    let is_missing = |role_id: &str| {
        role_id == guild_id
            || known.is_some_and(|server| server.roles.iter().all(|role| role.id != role_id))
    };
    if tiers.iter().any(|(_, role_id)| is_missing(role_id)) {
        return Err(wrong(&t("api.reputation_tier_role_missing")));
    }
    Ok(())
}

/// What the journal tells of the settings now in force.
fn told(saved: &config::Model, tiers: usize) -> String {
    let reaction = if saved.reaction_enabled {
        saved
            .reaction_emojis
            .as_deref()
            .unwrap_or_default()
            .join(" ")
    } else {
        "non".to_string()
    };
    format!(
        "Limite par jour : {} vote(s), réaction : {reaction}, gains : {} XP / {} pièce(s), \
         {tiers} palier(s), annonce : {}, garde-fous : compte {} j, ancienneté {} j, \
         même membre tous les {} j, {} rôle(s) et {} salon(s) exclus.",
        saved.daily_limit,
        saved.xp_per_rep,
        saved.coins_per_rep,
        saved.announce_channel_id.as_deref().unwrap_or("aucune"),
        saved.min_account_age_days,
        saved.min_member_days,
        saved.same_member_cooldown_days,
        saved.excluded_role_ids.as_deref().unwrap_or_default().len(),
        saved
            .excluded_channel_ids
            .as_deref()
            .unwrap_or_default()
            .len(),
    )
}

/// `PATCH /reputation/config`: only what is sent changes. The tiers sent
/// replace all of those in place.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let rights = Sections::of(db, &member, REPUTATION)
        .await?
        .rights(REPUTATION);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let Sent {
        mut row,
        emojis,
        is_reaction_on,
        tiers,
    } = Sent::read(&body)?;
    if let Some(tiers) = &tiers {
        check_roles(guild_id, tiers).await?;
    }
    let data_id = data_server(db, guild_id).await;

    // A reaction without any emoji would do nothing, without a word.
    if is_reaction_on == Some(true) || emojis.as_ref().is_some_and(Vec::is_empty) {
        let current = config::Entity::find_by_id(data_id.as_str()).one(db).await?;
        let was_on = current.as_ref().is_some_and(|saved| saved.reaction_enabled);
        let current = current.and_then(|saved| saved.reaction_emojis);
        let has_emoji = emojis.or(current).is_some_and(|emojis| !emojis.is_empty());
        if is_reaction_on.unwrap_or(was_on) && !has_emoji {
            return Err(wrong(&t("api.reputation_reaction_without_emoji")));
        }
    }

    let transaction = db.begin().await?;
    row.guild_id = Set(data_id.clone());
    let saved = create_or_change(&transaction, row, &[config::Column::GuildId]).await?;
    if let Some(tiers) = &tiers {
        tier::Entity::delete_many()
            .filter(tier::Column::GuildId.eq(data_id.as_str()))
            .exec(&transaction)
            .await?;
        if !tiers.is_empty() {
            let rows = tiers.iter().map(|(threshold, role_id)| tier::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.clone()),
                threshold: Set(*threshold),
                role_id: Set(role_id.clone()),
            });
            tier::Entity::insert_many(rows)
                .exec_without_returning(&transaction)
                .await?;
        }
    }
    let tiers = tier::Entity::find()
        .select_only()
        .columns([tier::Column::Threshold, tier::Column::RoleId])
        .filter(tier::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(tier::Column::Threshold)
        .into_tuple::<(i32, String)>()
        .all(&transaction)
        .await?;
    transaction.commit().await?;

    let details = told(&saved, tiers.len());
    let entry = journal::Entry {
        module: "Réputation",
        action: "Mise à jour configuration Réputation",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, guild_id).await;
    tell_pages(guild_id, live_updates::REPUTATION);
    Ok(Json(json!({ "config": shown(Some(&saved), &tiers) })).into_response())
}
