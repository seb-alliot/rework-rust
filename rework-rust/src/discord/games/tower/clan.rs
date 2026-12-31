//! The week of the clan tower, followed every minute: opened, announced, then closed and
//! told (`runClanTowerCycle` of `rpgClanTowerService.ts`).
use runique::{prelude::*, translation::Lang};

use base_discord::{
    requests::messages::{self, Message},
    server_content::channels,
};
use base_writing::{discord_text::without_format, format::grouped_number};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    server::servers::is_served_here,
};
use entities_games::rpg_clan_tower_event::Model as Week;
use guild_core::language;
use guild_economy::tower::clan::week::{self, Award, ClanTower, Closed};
use guild_progression::clans::points_feed::{self, clan_name};

const LONGEST_NAME: usize = 60;

/// Every minute: closes the weeks that are over, those of a tower turned off included, then
/// opens and announces those of each server. One that fails doesn't hold back the others.
pub async fn run_cycle(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    for week in week::over(db, is_served_here).await? {
        if let Err(error) = close(db, &week).await {
            tracing::error!(%error, guild_id = %week.guild_id, "Tour de clan non close");
        }
    }
    for guild_id in week::servers_on(db, is_served_here).await? {
        if let Err(error) = follow(db, &guild_id).await {
            tracing::error!(%error, guild_id, "Tour de clan non suivie");
        }
    }
    Ok(())
}

async fn follow(db: &ADb, guild_id: &str) -> Result<(), DbErr> {
    let Some(tower) = ClanTower::of(db, guild_id.to_string()).await? else {
        return Ok(());
    };
    tower.open_due(db).await?;
    let settings = tower.settings();
    let Some(channel_id) = settings.announce_channel_id else {
        return Ok(());
    };
    let Some(week) = tower.to_announce(db).await? else {
        return Ok(());
    };
    let lang = language::chosen(db, guild_id).await;
    let end = format!("<t:{}:F>", week.ends_at.and_utc().timestamp());
    let points = settings.points_per_floor.to_string();
    let title = said_with(
        lang,
        "clan_tower_announce_title",
        &[("name", settings.name)],
    );
    let about = [("end", end.as_str()), ("points", points.as_str())];
    let body = said_with(lang, "clan_tower_announce_body", &about);
    if announce(guild_id, channel_id, format!("## {title}\n{body}")).await {
        week::mark_announced(db, &week).await?;
    }
    Ok(())
}

/// `false` when nobody could be told: the next minute tries again, for a while.
async fn announce(guild_id: &str, channel_id: &str, text: String) -> bool {
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            tracing::warn!(guild_id, channel_id, "salon de la Tour de clan introuvable");
            return false;
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon de la Tour de clan illisible");
            return false;
        }
    }
    let sent = messages::post(channel_id, &Message::text(text)).await;
    sent.inspect_err(|error| {
        tracing::warn!(%error, guild_id, channel_id, "Tour de clan non annoncée");
    })
    .is_ok()
}

/// Pays the clans, then tells how they did in the channel that follows their points.
async fn close(db: &ADb, week: &Week) -> Result<(), DbErr> {
    let Some(closed) = week::close(db, week).await? else {
        return Ok(());
    };
    let results = results_of(&closed, language::chosen(db, &week.guild_id).await);
    if let Err(error) = points_feed::post(db, &week.guild_id, &results).await {
        tracing::warn!(%error, guild_id = %week.guild_id, "bilan de la Tour de clan non publié");
    }
    Ok(())
}

fn results_of(closed: &Closed, lang: Lang) -> String {
    let name = without_format(&closed.name);
    let header = said_with(lang, "clan_tower_results_header", &[("name", &name)]);
    let mut lines = vec![format!("**{header}**")];
    if closed.awards.is_empty() {
        lines.push(said(lang, "clan_tower_results_empty"));
    }
    lines.extend(closed.awards.iter().map(|award| line_of(award, lang)));
    lines.join("\n")
}

fn line_of(award: &Award, lang: Lang) -> String {
    let best = award.climbers.first();
    let user = best.map_or_else(|| "-".to_string(), |best| format!("<@{}>", best.user_id));
    let count = best.map_or(0, |best| best.floors).to_string();
    let points = grouped_number(award.total, lang.code());
    let name = clan_name(&award.name, LONGEST_NAME);
    let (rank, floors) = (award.rank.to_string(), award.floors.to_string());
    let values: [(&str, &str); 6] = [
        ("rank", &rank),
        ("floors", &floors),
        ("points", &points),
        ("user", &user),
        ("count", &count),
        // Last: a name may hold braces of its own.
        ("clan", &name),
    ];
    said_with(lang, "clan_tower_results_line", &values)
}
