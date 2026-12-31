//! The channel a click is about, and who clicks, before anything is done.
use runique::{
    prelude::{Duration, tokio},
    translation::Lang,
};

use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, sending::calls::Call};
use guild_temp_voice::open::{self, TempChannel};

use super::{answers::Answers, asked::Asked, click::Click};
use crate::{
    actions::Stop,
    around,
    life::{of_discord, taking_up},
    texts::panel,
};

/// What may be read before a form opens: Discord waits three seconds for it.
const LONGEST_READING: Duration = Duration::from_secs(2);

/// The click, and why nothing can be done of it any more: Discord closed it already. It is
/// only noted then.
pub struct Found<'a> {
    pub click: Click<'a>,
    pub too_late: Option<Failed>,
}

pub async fn read<'a>(
    asked: &Asked<'a>,
    answers: &'a Answers<'a>,
    channel_id: &str,
) -> Result<Found<'a>, Stop> {
    let open = find(asked.call, answers, channel_id).await?;
    let too_late = if asked.opens_form() {
        None
    } else {
        answers.acknowledge().await.err()
    };
    let reading = Click::read(asked.call, answers, channel_id, open);
    let click = if asked.opens_form() {
        let read = tokio::time::timeout(LONGEST_READING, reading).await;
        read.map_err(|_| Failed::Undelivered("droits lus trop lentement pour une fenêtre"))?
    } else {
        reading.await
    };
    let click = click.map_err(of_discord)?;
    let click = click.ok_or(Failed::Undelivered("serveur sans réglages, ou quitté"))?;
    Ok(Found { click, too_late })
}

async fn find(call: &Call, answers: &Answers<'_>, channel_id: &str) -> Result<TempChannel, Stop> {
    // The bot may have just started, or taken the module over: finding the channels again
    // takes longer than Discord waits.
    let known = open::read(channel_id);
    if known.is_none_or(|open| !taking_up::is_done(&open.guild_id)) {
        answers.acknowledge().await?;
        let (db, clicked_in) = (&call.engine.db, call.guild_id.clone());
        // A private message doesn't say which server it is about.
        let guild_id = match clicked_in {
            Some(guild_id) => Some(guild_id),
            None => open::server_of(db, channel_id).await?,
        };
        if let Some(guild_id) = guild_id
            && !taking_up::make_sure(&call.engine, &guild_id).await
        {
            return Err(Failed::Undelivered("vocaux temporaires pas encore repris").into());
        }
    }
    let told = |name| Stop::Told(panel(answers.lang(), name));
    let open = open::read(channel_id).ok_or_else(|| told("err_not_temp"))?;
    let clicked_in = call.guild_id.as_ref();
    if clicked_in.is_some_and(|guild_id| *guild_id != open.guild_id) {
        return Err(told("claim_stale"));
    }
    Ok(open)
}

/// Nothing is known of who clicks, or of where: says so in place of what was shown.
pub async fn give_up(
    call: &Call,
    answers: &Answers<'_>,
    channel_id: &str,
    stop: Stop,
) -> Result<(), Failed> {
    match stop {
        Stop::Told(text) => {
            answers.tell(text).await;
            Ok(())
        }
        Stop::Failed(failure) => {
            if !failure.is_expired() {
                let lang = spoken_in(call, channel_id).await;
                answers.speak(lang);
                let why = panel(answers.lang(), "err_action_failed");
                answers.tell_failure(why).await;
            }
            Err(failure)
        }
    }
}

/// The language of the server of the channel, as far as it can be known.
async fn spoken_in(call: &Call, channel_id: &str) -> Lang {
    if call.guild_id.is_some() {
        return call.lang;
    }
    let Some(open) = open::read(channel_id) else {
        return call.lang;
    };
    match server::server(&open.guild_id).await {
        Ok(server) => match &*server {
            Some(server) => around::language_of(&call.engine, server).await,
            None => call.lang,
        },
        Err(_) => call.lang,
    }
}
