//! `GET /tag-automod`: the settings, the rules, the latest waves, and what the
//! bot did over a week.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::{Doing, enter, fleet, rules, settings};
use crate::{
    common::{db::now, response::Failure, whole_row::whole_row},
    discord::identities::tag_badge,
    entities::{
        discord_external_guild as known_server, member_profile as profile,
        tag_automod_config as config, tag_automod_event as event, tag_automod_rule as rule,
        tag_wave as wave,
    },
    guild::{access::Own, network::data_server, raid_protection::jail},
};

const DAYS_COUNTED: i64 = 7;
const MOST_WAVES: u64 = 5;
/// From how many servers a warning about a tag is worth showing.
const FEWEST_WARNINGS: u32 = 3;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let start = now() - chrono::TimeDelta::days(DAYS_COUNTED);

    let own_tag = known_server::Entity::find()
        .select_only()
        .columns([known_server::Column::Tag, known_server::Column::Badge])
        .filter(known_server::Column::GuildId.eq(guild_id))
        .into_tuple::<(Option<String>, Option<String>)>()
        .one(db);
    let with_another_tag = profile::Entity::find()
        .filter(profile::Column::GuildId.eq(data_id.as_str()))
        .filter(profile::Column::GuildLeftAt.is_null())
        .filter(profile::Column::PrimaryGuildId.is_not_null())
        .filter(profile::Column::PrimaryGuildId.ne(guild_id))
        .count(db);
    let by_status = event::Entity::find()
        .select_only()
        .column(event::Column::Status)
        .column_as(event::Column::Id.count(), "events")
        .filter(event::Column::GuildId.eq(data_id.as_str()))
        .filter(event::Column::CreatedAt.gte(start))
        .group_by(event::Column::Status)
        .into_tuple::<(String, i64)>()
        .all(db);
    let (saved, rules, own_tag, with_another_tag, by_status, waves, has_jail) = tokio::try_join!(
        config::Entity::find_by_id(guild_id).one(db),
        rule::Entity::find()
            .filter(rule::Column::GuildId.eq(data_id.as_str()))
            .order_by_asc(rule::Column::CreatedAt)
            .all(db),
        own_tag,
        with_another_tag,
        by_status,
        wave::Entity::find()
            .filter(wave::Column::GuildId.eq(data_id.as_str()))
            .order_by_desc(wave::Column::CreatedAt)
            .limit(MOST_WAVES)
            .all(db),
        jail::is_set_up(db, guild_id),
    )?;
    let targets: Vec<&str> = rules
        .iter()
        .filter_map(|rule| rule.target_guild_id.as_deref())
        .collect();
    let warnings = fleet::warnings_about(db, &targets).await?;

    let is_configured = saved.is_some();
    let rules: Vec<Value> = rules
        .iter()
        .map(|rule| {
            let warned = rule
                .target_guild_id
                .as_ref()
                .and_then(|server| warnings.get(server));
            let mut shown = rules::shown(rule);
            shown["fleetBlocks"] = json!(warned.copied().unwrap_or(0));
            shown
        })
        .collect();
    let (tag, badge) = own_tag.unwrap_or_default();
    let badge_url = badge
        .filter(|badge| !badge.is_empty())
        .map(|badge| tag_badge(guild_id, &badge));
    let events: i64 = by_status.iter().map(|(_, events)| events).sum();
    let by_status: Map<String, Value> = by_status
        .into_iter()
        .map(|(status, events)| (status, json!(events)))
        .collect();
    let waves: Vec<Value> = waves.iter().map(whole_row).collect();
    Ok(Json(json!({
        "config": saved.map_or_else(settings::usual, settings::shown),
        "configured": is_configured,
        "rules": rules,
        "maxRules": rules::MOST_RULES,
        "ownTag": tag,
        "ownBadgeUrl": badge_url,
        "jailConfigured": has_jail,
        "fleetMinReporters": FEWEST_WARNINGS,
        "stats": {
            "membersWithOtherTag": with_another_tag,
            "events7d": events,
            "byStatus": by_status,
        },
        "waves": waves,
    }))
    .into_response())
}
