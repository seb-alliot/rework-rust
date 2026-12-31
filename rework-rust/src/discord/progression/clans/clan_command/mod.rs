//! `/clan`: the clans of the server, their ranking, and what is done to all their members
//! at once.
// Bot: commands/community/clan.ts.
mod lists;
mod past_seasons;

use runique::{prelude::*, translation::with_lang};

use base_database::server_part::ServerPart;
use base_discord::requests::messages::Message;
use base_web::response::Failure;
use discord_shared::{
    checks::{failures::Failed, moderators::manages_server},
    language::{said, said_with},
    sending::calls::{CommandCall, Suggestion},
};
use entities_community_life::clan;
use guild_clans::{
    bets::{betting::Betting, overview},
    group_tasks::{Asker, clearing, deduplication, distribution},
};
use guild_core::network::data_server;
use guild_progression::clans::ServerClans;

/// The amounts are written the French way in both languages.
const FRENCH: &str = "fr";

/// The clans whose name has what is typed.
pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    const MOST: u64 = 25;

    let (Some(guild_id), Some((_, typed))) = (&call.guild_id, call.typed()) else {
        return Ok(());
    };
    let db = &call.engine.db;
    let data_id = data_server(db, guild_id).await;
    let names: Vec<String> = search!(clan::Entity => GuildId eq data_id, Name icontains typed)
        .limit(MOST)
        .into_select()
        .select_only()
        .column(clan::Column::Name)
        .into_tuple()
        .all(db)
        .await?;
    let names = names.into_iter().map(|name| Suggestion {
        value: name.clone(),
        name,
    });
    let names: Vec<Suggestion> = names.collect();
    call.suggest(&names).await
}

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let lang = call.lang;
    let refuse = |why: &str| Message::text(said(lang, &format!("c4_clan_{why}")));
    let Some(guild_id) = &call.guild_id else {
        return call.answer_privately(&refuse("guild_only")).await;
    };
    let db = &call.engine.db;
    let settings = ServerClans::of_server(db, guild_id.as_str()).await?;
    let Some(settings) = settings.filter(|settings| settings.clans_enabled) else {
        return call.answer_privately(&refuse("module_disabled")).await;
    };
    let page = lists::Page {
        call,
        guild_id,
        data_id: data_server(db, guild_id).await,
        season: settings.current_clan_season,
    };
    let path = call.path();
    let asked = path.first().copied().unwrap_or_default();
    let answer = match asked {
        "list" | "leaderboard" | "info" => {
            call.answer_later().await?;
            match asked {
                "list" => page.list().await?,
                "leaderboard" => page.leaderboard().await?,
                _ => page.info().await?,
            }
        }
        "historique" => {
            call.answer_later_privately().await?;
            past_seasons::shown(&page).await?
        }
        // What the ranking doesn't tell of the others: what they owe.
        "paris" => {
            call.answer_later_privately().await?;
            own_bets(call, guild_id).await?
        }
        "distribute" | "clear" | "dedupe" => {
            if !manages_server(call) {
                return call.answer_privately(&refuse("admin_required")).await;
            }
            call.answer_later_privately().await?;
            Message::text(start_task(call, &page, asked).await)
        }
        _ => return Ok(()),
    };
    call.edit_answer(&answer).await
}

async fn own_bets(call: &CommandCall, guild_id: &str) -> Result<Message, Failed> {
    let db = &call.engine.db;
    let betting = Betting::of_server(db, guild_id).await?;
    let (Some(betting), Some(member)) = (betting, call.described_member()) else {
        return Ok(Message::text(said(call.lang, "c4_clan_paris_disabled")));
    };
    let shown = overview::of_member(db, &betting, &member, call.lang).await?;
    Ok(Message::embed(shown))
}

/// Starts what goes over all the members; gives what is said of it, a refusal included.
async fn start_task(call: &CommandCall, page: &lists::Page<'_>, asked: &str) -> String {
    let asker = Asker {
        guild_id: page.guild_id.to_owned(),
        data_id: page.data_id.clone(),
        who: format!("{} ({})", call.user.name, call.user_id),
    };
    let engine = &call.engine;
    let started = async {
        match asked {
            "distribute" => distribution::start(engine, asker).await,
            "clear" => clearing::start(engine, asker).await,
            _ => deduplication::start(engine, asker).await,
        }
    };
    let failure = match with_lang(call.lang, started).await {
        Ok(started) => return started,
        Err(failure) => failure,
    };
    let why = match failure {
        refused @ Failure::Refused(..) => refused.said(),
        other => {
            let failure = Failed::from(other);
            tracing::error!(%failure, asked, "opération sur les clans non lancée");
            Some(failure.told().to_owned())
        }
    };
    let why = why.unwrap_or_default();
    said_with(call.lang, "c4_clan_error", &[("message", &why)])
}
