//! `GET /tag-automod`: the settings, the rules, the latest waves, and what the
//! bot did over a week.
use std::collections::BTreeMap;

use runique::prelude::{serde_json::Value, *};

use super::{
    Doing, enter, fleet,
    rules::{self, ShownRule},
    shown_settings::{ShownSettings, USUAL_SETTINGS, shown_settings},
};
use base_database::{db::now, whole_row::whole_row};
use base_discord_people::identities::tag_badge;
use base_web::response::Failure;
use entities_measures::discord_external_guild as known_server;
use entities_protection::{
    tag_automod_config as config, tag_automod_event as event, tag_automod_rule as rule,
    tag_wave as wave,
};
use entities_servers::member_profile as profile;
use guild_core::{access::Own, network::data_server};
use guild_raid_protection::jail;

const DAYS_COUNTED: i64 = 7;
const MOST_WAVES: u64 = 5;
/// From how many servers a warning about a tag is worth showing.
const FEWEST_WARNINGS: u32 = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewAnswer<'a> {
    pub config: ShownSettings<'a>,
    pub configured: bool,
    pub rules: Vec<ListedRule<'a>>,
    pub max_rules: u64,
    pub own_tag: Option<String>,
    pub own_badge_url: Option<String>,
    pub jail_configured: bool,
    pub fleet_min_reporters: u32,
    pub stats: OverviewStats,
    pub waves: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewStats {
    pub members_with_other_tag: u64,
    pub events7d: i64,
    pub by_status: BTreeMap<String, i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRule<'a> {
    #[serde(flatten)]
    pub rule: ShownRule<'a>,
    /// How many other servers warn against the one it aims at.
    pub fleet_blocks: usize,
}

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

    let rules = rules
        .iter()
        .map(|rule| {
            let target = rule.target_guild_id.as_ref();
            let warned = target.and_then(|server| warnings.get(server));
            ListedRule {
                rule: rules::shown_rule(rule),
                fleet_blocks: warned.copied().unwrap_or(0),
            }
        })
        .collect();
    let (tag, badge) = own_tag.unwrap_or_default();
    let badge_url = badge
        .filter(|badge| !badge.is_empty())
        .map(|badge| tag_badge(guild_id, &badge));
    let events: i64 = by_status.iter().map(|(_, events)| events).sum();
    let waves: Vec<Value> = waves.iter().map(whole_row).collect();
    Ok(Json(OverviewAnswer {
        config: saved.as_ref().map_or(USUAL_SETTINGS, shown_settings),
        configured: saved.is_some(),
        rules,
        max_rules: rules::MOST_RULES,
        own_tag: tag,
        own_badge_url: badge_url,
        jail_configured: has_jail,
        fleet_min_reporters: FEWEST_WARNINGS,
        stats: OverviewStats {
            members_with_other_tag: with_another_tag,
            events7d: events,
            by_status: by_status.into_iter().collect(),
        },
        waves,
    })
    .into_response())
}
