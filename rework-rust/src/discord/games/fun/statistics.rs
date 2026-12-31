//! `/counting-stats`: where a game stands, and its best players.
// Bot: countingStats.ts, countingStatsService.ts, funScoreService.ts.
use runique::prelude::*;

use crate::{
    channels::games_on,
    scores::{
        Game,
        counting::{best_of, moment},
    },
};
use base_discord::{
    Refusal,
    requests::messages::{Embed, Message},
    server_content::server,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds, panels::PRIMARY},
    sending::calls::CommandCall,
};
use entities_community_life::{fun_counting_player as counting, fun_game_player::Entity};
use guild_fun::ServerGames;

const PLAYERS_SHOWN: u64 = 10;

/// The game asked and its channel; `None` when it isn't played on the server. Without a
/// game, the counting.
fn asked<'a>(call: &CommandCall, games: &'a ServerGames) -> Option<(Option<Game>, &'a str)> {
    let (game, channel) = match call.text("game") {
        Some("word_chain") => (Some(Game::WordChain), &games.fun_word_chain_channel_id),
        Some("guess_number") => (Some(Game::GuessNumber), &games.fun_guess_number_channel_id),
        Some("emoji_riddle") => (Some(Game::EmojiRiddle), &games.fun_emoji_riddle_channel_id),
        Some("never_say") => (Some(Game::NeverSay), &games.fun_never_say_channel_id),
        _ => (None, &games.fun_counting_channel_id),
    };
    let channel = channel.as_deref().filter(|id| !id.is_empty())?;
    Some((game, channel))
}

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let games = games_on(&call.engine, guild_id).await?;
    let Some((game, channel_id)) = (*games).as_ref().and_then(|games| asked(call, games)) else {
        let title = said(call.lang, "fun_stats_title");
        let why = said(call.lang, "fun_stats_disabled");
        let refusal = embeds::failure(call.lang, &title, why).await;
        return call.answer_privately(&Message::embed(refusal)).await;
    };
    let server = server::server(guild_id).await.map_err(Refusal::from)?;
    let name = (*server).as_ref().map_or("", |server| server.name.as_str());
    let embed = match game {
        Some(game) => of_game(call, guild_id, game, name).await?,
        None => of_counting(call, guild_id, channel_id, name).await?,
    };
    call.answer(&Message::embed(embed)).await
}

async fn of_counting(
    call: &CommandCall,
    guild_id: &str,
    channel_id: &str,
    server_name: &str,
) -> Result<Embed, DbErr> {
    let (db, lang) = (&call.engine.db, call.lang);
    let own = (guild_id.to_string(), call.user_id.clone());
    let (state, best, me) = tokio::try_join!(
        guild_fun::games(db, guild_id),
        best_of(db, guild_id, PLAYERS_SHOWN),
        counting::Entity::find_by_id(own).one(db),
    )?;
    let told = |name: &str, key: &str, value: &str| said_with(lang, name, &[(key, value)]);
    let points = |score: i32| told("counting_points", "score", &score.to_string());
    let (score, correct, failed) = me.map_or((0, 0, 0), |me| (me.score, me.correct, me.failed));
    let (user, channel) = (format!("<@{}>", call.user_id), format!("<#{channel_id}>"));
    let when = moment(state.counting_updated_at, lang);
    let mut lines = vec![
        told(
            "counting_stats_current",
            "current",
            &state.counting_current.to_string(),
        ),
        told(
            "counting_stats_record",
            "record",
            &state.counting_record.to_string(),
        ),
        String::new(),
        told("counting_stats_channel", "channel", &channel),
        String::new(),
        told("counting_stats_last_activity", "when", &when),
        String::new(),
        format!("## {}", told("counting_stats_user_title", "user", &user)),
        told("counting_stats_user_score", "points", &points(score)),
        told("counting_stats_user_correct", "count", &correct.to_string()),
        told("counting_stats_user_failed", "count", &failed.to_string()),
    ];
    if !best.is_empty() {
        lines.push(String::new());
        lines.push(format!("## {}", said(lang, "counting_stats_top_title")));
        lines.extend(best.iter().zip(1..).map(|(player, rank)| {
            let (correct, failed) = (player.correct.to_string(), player.failed.to_string());
            let values = [
                ("points", &*points(player.score)),
                ("correct", &correct),
                ("failed", &failed),
            ];
            let line = said_with(lang, "counting_stats_top_line", &values);
            format!("{rank}. <@{}> {line}", player.user_id)
        }));
    }
    let footer = said(lang, "counting_stats_footer");
    Ok(Embed {
        title: format!("📊 {}", said(lang, "counting_stats_title")),
        description: Some(lines.join("\n")),
        color: PRIMARY,
        footer: Some(format!("{server_name} | {footer}")),
        ..Embed::default()
    })
}

async fn of_game(
    call: &CommandCall,
    guild_id: &str,
    game: Game,
    server_name: &str,
) -> Result<Embed, DbErr> {
    let (db, lang) = (&call.engine.db, call.lang);
    let own = (
        guild_id.to_string(),
        call.user_id.clone(),
        game.key().to_string(),
    );
    let best = search!(Entity =>
        GuildId eq guild_id, Game eq game.key(), Score gt 0, desc Score);
    let (best, me) = tokio::try_join!(
        best.limit(PLAYERS_SHOWN).all(db),
        Entity::find_by_id(own).one(db),
    )?;

    let mut lines = Vec::new();
    if game == Game::WordChain {
        let state = guild_fun::games(db, guild_id).await?;
        let length = state.word_chain_length.to_string();
        let record = state.word_chain_record.to_string();
        let values = [("length", length.as_str()), ("record", &record)];
        lines.push(said_with(lang, "fun_chain_stats", &values));
        lines.push(String::new());
    }
    let score = game.told_score(me.map_or(0, |me| me.score), lang);
    lines.push(format!("<@{}> : {score}", call.user_id));
    lines.push(String::new());
    lines.push(format!("## {}", said(lang, "counting_stats_top_title")));
    if best.is_empty() {
        lines.push(said(lang, "fun_stats_empty"));
    }
    lines.extend(best.iter().zip(1..).map(|(player, rank)| {
        let score = game.told_score(player.score, lang);
        format!("{rank}. <@{}> {score}", player.user_id)
    }));
    Ok(Embed {
        title: format!("📊 {}", game.title(lang)),
        description: Some(lines.join("\n")),
        color: PRIMARY,
        footer: Some(server_name.to_string()),
        ..Embed::default()
    })
}
