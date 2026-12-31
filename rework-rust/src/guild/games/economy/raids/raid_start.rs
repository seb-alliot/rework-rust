//! `POST /economy/raid/start`: a raid opened right now, without waiting for the
//! day the server set, and announced at once (`startRaidNow` in
//! `rpgRaidService.ts`, `announceOpenRaid` in `rpgRaidPanel.ts`).
use std::ops::RangeInclusive;

use runique::{
    aliases::ADb,
    chrono::TimeDelta,
    prelude::{serde_json::json, *},
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
    translation::Lang,
};

use super::{raid_boss_changes::write_missing, week::Raising};
use crate::{
    enter, formulaires::TEAM_MODES, game_settings::settings, in_words_of_bot, record_write,
};
use base_database::{db::now, whole_row::whole_row};
use base_discord::requests::messages::{
    self, Embed, Mentions, Message,
    components::{Button, Component, Style},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    economy_config::Model as Chosen,
    rpg_raid::{ActiveModel, Column, Entity, Model},
};
use guild_core::{access::InGuild, language, network::data_server_of};

pub(super) const SCHEDULED: &str = "SCHEDULED";
pub(super) const OPEN: &str = "OPEN";

/// What the bot answers the button of the announcement by.
pub const ATTACK: &str = "rpg_raid_attack";
const DANGER: u32 = 0xed_42_45;

/// The bot tries an announcement again for that long after the opening.
const ANNOUNCED_AGAIN_WITHIN: TimeDelta = TimeDelta::minutes(10);

const HEALTH_BOUND: RangeInclusive<i32> = 500..=2_000_000_000;
const REWARD: RangeInclusive<i32> = 0..=1_000_000;

/// The numbers of a raid, frozen when it opens: the team that strikes first
/// and the one that strikes the next day run the same race.
pub fn frozen_settings(chosen: &Chosen) -> ActiveModel {
    let within = |number: i32, limits: RangeInclusive<i32>| {
        Set(Ord::clamp(number, *limits.start(), *limits.end()))
    };
    let mode = TEAM_MODES
        .iter()
        .find(|mode| **mode == chosen.raid_team_mode);
    ActiveModel {
        team_mode: Set((*mode.unwrap_or(&TEAM_MODES[0])).to_string()),
        health_per_member: within(chosen.raid_health_per_member, 100..=10_000_000),
        health_floor: within(chosen.raid_health_floor, HEALTH_BOUND),
        health_cap: within(chosen.raid_health_cap, HEALTH_BOUND),
        assaults_per_member: within(chosen.raid_assaults_per_member, 1..=20),
        bought_assaults_max: within(chosen.raid_bought_assaults_max, 0..=20),
        consolation_share: within(chosen.raid_consolation_share, 0..=100),
        energy_cost: within(chosen.raid_energy_cost, 0..=100),
        xp_reward: within(chosen.raid_xp_reward, REWARD),
        coin_reward: within(chosen.raid_coin_reward, REWARD),
        clan_points: within(chosen.raid_clan_points, 0..=100_000),
        announce_channel_id: Set(chosen.raid_channel_id.clone()),
        ..<ActiveModel as Default>::default()
    }
}

/// `POST /economy/raid/start`.
pub async fn start(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let chosen = settings::of_server(db, &data_id).await?;
    if !chosen.enabled || !chosen.raid_enabled {
        return Err(Failure::because(StatusCode::FORBIDDEN, "api.raid_disabled"));
    }
    write_missing(db, &data_id).await?;
    let raid = open(db, &chosen).await?;
    announce(db, &raid, &chosen).await;

    let details = format!("{} jusqu'au {}", raid.boss_name, iso_date(&raid.closes_at));
    let action = "Lancement manuel du raid";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true, "raid": whole_row(&raid) })).into_response())
}

/// Opens the raid to come, or a new one: two raids at once would pay the
/// rewards of the week twice.
pub async fn open(db: &ADb, chosen: &Chosen) -> Result<Model, Failure> {
    let data_id = chosen.guild_id.as_str();
    let transaction = db.begin().await?;
    // Two members who start it together: the second one waits, then finds it.
    chosen.hold_raids(&transaction).await?;
    // Read before the open one: the clock of the bot may be opening it.
    let next = search!(Entity => GuildId eq data_id, Status eq SCHEDULED, asc OpensAt)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let is_open = search!(Entity => GuildId eq data_id, Status eq OPEN)
        .into_select()
        .count(&transaction)
        .await?
        > 0;
    if is_open {
        return Err(Failure::because(
            StatusCode::CONFLICT,
            "api.raid_already_open",
        ));
    }

    let opens_at = now();
    let lasts = Ord::clamp(chosen.raid_duration_hours, 1, 168);
    let window = ActiveModel {
        status: Set(OPEN.to_string()),
        opens_at: Set(opens_at),
        closes_at: Set(opens_at + TimeDelta::hours(i64::from(lasts))),
        ..frozen_settings(chosen)
    };
    let raid = if let Some(next) = next {
        // Its boss stays: the server already announced it.
        let row = ActiveModel {
            id: Unchanged(next.id),
            ..window
        };
        row.update(&transaction).await?
    } else {
        let raid = chosen.new_raid(&transaction, window).await?;
        raid.ok_or_else(|| Failure::because(StatusCode::CONFLICT, "api.raid_without_boss"))?
    };
    transaction.commit().await?;
    Ok(raid)
}

/// Announces the raid, unless the bot did. What fails is told, nothing more:
/// the raid is open, and the bot tries again for a while.
pub async fn announce(db: &ADb, raid: &Model, chosen: &Chosen) {
    let channel_id = raid.announce_channel_id.as_deref();
    let Some(channel_id) = channel_id.filter(|id| !id.is_empty()) else {
        return;
    };
    if chosen.raid_announce == "NONE" {
        return;
    }
    // Marked before it is sent, so that the bot doesn't send it too.
    let marked = Entity::update_many()
        .col_expr(Column::AnnouncedAt, Expr::value(now()))
        .filter(Column::Id.eq(raid.id.as_str()))
        .filter(Column::AnnouncedAt.is_null())
        .exec(db)
        .await;
    match marked {
        Ok(marked) if marked.rows_affected == 0 => return,
        Ok(_) => {}
        Err(error) => {
            tracing::error!(%error, "annonce du raid non marquée");
            return;
        }
    }
    let role_id = chosen.raid_role_id.as_deref();
    let role_id = role_id.filter(|id| !id.is_empty() && chosen.raid_announce == "CHANNEL_ROLE");
    let lang = language::chosen(db, &raid.guild_id).await;
    let message = announcement(raid, None, role_id, &lang);
    let kept = match messages::post(channel_id, &message).await {
        Ok(message_id) => {
            let written = Expr::value(message_id);
            Entity::update_many().col_expr(Column::AnnounceMessageId, written)
        }
        Err(error) => {
            tracing::warn!(%error, guild_id = %raid.guild_id, "annonce du raid impossible");
            if now() - raid.opens_at >= ANNOUNCED_AGAIN_WITHIN {
                return;
            }
            Entity::update_many()
                .col_expr(Column::AnnouncedAt, Expr::value(None::<NaiveDateTime>))
                .filter(Column::Status.eq(OPEN))
                .filter(Column::AnnounceMessageId.is_null())
        }
    };
    let kept = kept.filter(Column::Id.eq(raid.id.as_str())).exec(db).await;
    if let Err(error) = kept {
        tracing::error!(%error, "annonce du raid non retenue");
    }
}

/// The announcement and its button. `teams` tells how far each one is, once one struck.
pub fn announcement(
    raid: &Model,
    teams: Option<String>,
    role_id: Option<&str>,
    lang: &Lang,
) -> Message {
    let attack = in_words_of_bot(lang, "rpg_raid_button_attack", &[]);
    let attack = Button::new(Style::Danger, ATTACK, attack).with_emoji("⚔️");
    Message {
        content: role_id.map(|id| format!("<@&{id}>")),
        mentions: role_id.map_or_else(Mentions::default, Mentions::of_role),
        ..Message::embed(raid_embed(raid, teams, lang))
    }
    .with_components(vec![Component::buttons(vec![attack])])
}

/// The raid under way, the same in its announcement and on the screen of a player.
pub fn raid_embed(raid: &Model, teams: Option<String>, lang: &Lang) -> Embed {
    let said = |text: &str, values: &[(&str, &str)]| in_words_of_bot(lang, text, values);
    let level = raid.boss_level.to_string();
    let closes = format!("<t:{}:R>", raid.closes_at.and_utc().timestamp());
    let about = [
        ("emoji", raid.boss_emoji.as_str()),
        ("boss", raid.boss_name.as_str()),
        ("level", level.as_str()),
        ("closes", closes.as_str()),
    ];
    let (assaults, energy) = (
        raid.assaults_per_member.to_string(),
        raid.energy_cost.to_string(),
    );
    let costs = [("assaults", assaults.as_str()), ("energy", energy.as_str())];
    Embed {
        title: said("rpg_raid_announce_title", &[]),
        description: Some(said("rpg_raid_announce_desc", &about)),
        color: DANGER,
        fields: vec![
            (
                said("rpg_raid_field_teams", &[]),
                teams.unwrap_or_else(|| said("rpg_raid_no_teams", &[])),
                false,
            ),
            (
                said("rpg_raid_field_rules", &[]),
                said("rpg_raid_rules", &costs),
                false,
            ),
        ],
        ..Embed::default()
    }
}
