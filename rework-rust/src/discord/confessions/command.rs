//! `/confession`: writing one, and what the administrators do.
use runique::prelude::DbErr;

use super::{
    forms::open_new,
    is_admin, place_of,
    texts::{removal, revealed},
};
use base_discord::{Refusal, requests::messages::Message};
use base_web::response::Failure;
use discord_shared::{
    calls::{Call, CommandCall},
    embeds::{failure, success},
    failures::Failed,
    language::{said, said_with},
};
use guild_confessions::{
    posts::{self, Removal},
    settings::Settings,
    settings_changes::save_from_command,
};

/// Between two confessions of a member, in seconds: a day.
const LONGEST_WAIT: i64 = 86_400;

/// What is done, or why it isn't.
type Told = Result<String, String>;

pub async fn confession(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let path = call.path();
    if path == ["send"] {
        return open_new(call).await;
    }
    call.answer_later_privately().await?;
    let told = if is_admin(call) {
        match path[..] {
            ["setup"] => set_up(call, guild_id).await?,
            ["reveal"] => reveal(call, guild_id).await?,
            ["delete"] => delete(call, guild_id).await?,
            _ => return Ok(()),
        }
    } else {
        Err(said(call.lang, "conf_err_admin_only"))
    };
    answer(call, told).await
}

async fn answer(call: &Call, told: Told) -> Result<(), Failed> {
    let title = said(call.lang, "conf_title_plain");
    let embed = match told {
        Ok(done) => success(call.lang, &title, done).await,
        Err(why) => failure(call.lang, &title, why).await,
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// What isn't said stays as it was.
async fn set_up(call: &CommandCall, guild_id: &str) -> Result<Told, Failed> {
    let mut wanted = Settings::read_or_usual(&call.engine.db, guild_id).await?;
    if let Some(channel) = call.channel("channel") {
        wanted.channel_id = Some(channel.id.to_string());
    }
    if let Some(log) = call.channel("log") {
        wanted.log_channel_id = Some(log.id.to_string());
    }
    if let Some(seconds) = call.integer("cooldown") {
        wanted.cooldown_seconds = seconds.clamp(0, LONGEST_WAIT) as i32;
    }
    let unfit = save_from_command(&call.engine, guild_id, &wanted)
        .await
        .map_err(failed)?;
    if let Some(unfit) = unfit {
        let why = format!("conf_err_{}", unfit.name());
        return Ok(Err(said(call.lang, &why)));
    }
    let shown = |id: &Option<String>| {
        id.as_ref()
            .map_or_else(|| "-".to_string(), |id| format!("<#{id}>"))
    };
    let channel = shown(&wanted.channel_id);
    let log = shown(&wanted.log_channel_id);
    let cooldown = wanted.cooldown_seconds.to_string();
    let values = [
        ("channel", channel.as_str()),
        ("log", log.as_str()),
        ("cooldown", cooldown.as_str()),
    ];
    Ok(Ok(said_with(call.lang, "conf_setup_done", &values)))
}

async fn reveal(call: &CommandCall, guild_id: &str) -> Result<Told, Failed> {
    let author = match numbered(call, guild_id).await? {
        Some(target) => {
            posts::reveal(place_of(call, guild_id), &target, &call.user_id, None).await?
        }
        None => None,
    };
    Ok(match author {
        Some(author) => Ok(revealed(call.lang, &author)),
        None => Err(said(call.lang, "conf_err_not_found")),
    })
}

async fn delete(call: &CommandCall, guild_id: &str) -> Result<Told, Failed> {
    let outcome = match numbered(call, guild_id).await? {
        Some(target) => posts::remove(place_of(call, guild_id), &target, &call.user_id).await?,
        None => Removal::NotFound,
    };
    let told = said(call.lang, removal(&outcome));
    Ok(match outcome {
        Removal::Done => Ok(told),
        _ => Err(told),
    })
}

/// The confession whose number was given.
async fn numbered(call: &CommandCall, guild_id: &str) -> Result<Option<posts::Target>, DbErr> {
    match call.integer("number") {
        Some(number) => posts::numbered(&call.engine.db, guild_id, number).await,
        None => Ok(None),
    }
}

fn failed(failure: Failure) -> Failed {
    match failure {
        Failure::Db(error) => error.into(),
        Failure::Discord(error) => Refusal::from(error).into(),
        // A server the database doesn't know: nothing the member can do.
        Failure::Refused(status, why) => DbErr::Custom(format!("{status} : {why}")).into(),
    }
}
