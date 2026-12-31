//! Where a member is in a hunt, and its ranking.
use runique::{chrono::TimeZone, prelude::*};

use crate::{PROGRESS, RANKING, after, event_of, zone};
use base_discord::requests::messages::Message;
use base_writing::sent_values::Filled;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_community_life::{
    event_ctf_challenge as challenge, event_ctf_solve as solve, event_participant as participant,
};
use guild_events::on_discord::{OVER, RUNNING, embed};

const RANKED: u64 = 10;
const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

pub async fn progress(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    let event_id = after(&call.custom_id, PROGRESS);
    let Some(event) = event_of(db, guild_id, event_id).await? else {
        let unknown = Message::text("❌ CTF introuvable.");
        return call.edit_answer(&unknown).await;
    };
    let challenges = search!(challenge::Entity => EventId eq event_id, asc SortOrder).all(db);
    let player = search!(participant::Entity =>
        EventId eq event_id, UserId eq call.user_id.as_str())
    .first(db);
    let (challenges, player) = tokio::try_join!(challenges, player)?;
    let solved = match &player {
        Some(player) => {
            search!(solve::Entity => ParticipantId eq player.id.as_str())
                .all(db)
                .await?
        }
        None => Vec::new(),
    };

    let lines: Vec<String> = challenges
        .iter()
        .map(|one| {
            let is_solved = solved.iter().any(|solve| solve.challenge_id == one.id);
            let icon = if is_solved { "✅" } else { "❌" };
            let line = format!("{icon} **{}** ({} pts)", one.title, one.points);
            match one.xp_reward {
                xp if xp > 0 => format!("{line} [+{xp} XP]"),
                _ => line,
            }
        })
        .collect();
    let list = if lines.is_empty() {
        "Aucun challenge dans ce CTF.".to_string()
    } else {
        lines.join("\n")
    };
    let total: i64 = challenges.iter().map(|one| i64::from(one.points)).sum();
    let theirs = player.map_or(0, |player| player.score);
    let told = format!("Score actuel : **{theirs}** / **{total}** pts\n\n{list}");
    let title = format!("🎯 Votre Progression : {}", event.title);
    let shown = embed(&title, Some(told), RUNNING);
    call.edit_answer(&Message::embed(shown)).await
}

pub async fn ranking(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    let event_id = after(&call.custom_id, RANKING);
    let known = event_of(db, guild_id, event_id).await?;
    let first = match known {
        Some(event) => {
            search!(participant::Entity => EventId eq event.id, desc Score, asc LastSolveAt)
                .limit(RANKED)
                .all(db)
                .await?
        }
        None => Vec::new(),
    };
    let zone = zone(db, guild_id).await?;
    let lines: Vec<String> = first
        .iter()
        .enumerate()
        .map(|(place, player)| {
            let medal = MEDALS.get(place).map(ToString::to_string);
            let medal = medal.unwrap_or_else(|| format!("{}.", place + 1));
            let name = player.user_tag.filled().or(player.username.filled());
            let name = name.unwrap_or(&player.user_id);
            let when = player.last_solve_at.map_or("N/A".to_string(), |at| {
                let at = zone.from_utc_datetime(&at);
                at.format("%d/%m/%Y à %H:%M:%S").to_string()
            });
            format!(
                "{medal} **{name}** - {} pts (résolu le : {when})",
                player.score
            )
        })
        .collect();
    let told = if lines.is_empty() {
        "Aucun participant pour le moment.".to_string()
    } else {
        lines.join("\n")
    };
    let shown = embed("📊 Classement CTF", Some(told), OVER);
    call.edit_answer(&Message::embed(shown)).await
}
