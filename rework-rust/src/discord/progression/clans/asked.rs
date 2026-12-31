//! What the TypeScript bot asks of the bets: the tournaments open predictions on their
//! matches and settle them, the assistants of the MCP server settle or call off a bet.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use discord_shared::{checks::failures::Failed, module::Request};
use guild_clans::bets::{
    opening::{self, NoPredictions, Predictions},
    verdict::{self, Place, Winning},
    words::Stopped,
};
use guild_core::{language::spoken_on, network::data_server};

fn read<'a, T: Deserialize<'a>>(request: &'a Request) -> Result<T, Failed> {
    T::deserialize(&request.body).map_err(|_| Failed::Undelivered("demande sur un pari illisible"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Opened<'a> {
    channel_id: Option<&'a str>,
    opened_by: &'a str,
    subject: &'a str,
    sides: Vec<String>,
}

pub async fn open_predictions(request: &Request) -> Result<Value, Failed> {
    let asked: Opened<'_> = read(request)?;
    let asked = Predictions {
        channel_id: asked.channel_id,
        opened_by: asked.opened_by,
        subject: asked.subject,
        sides: asked.sides,
    };
    let opened = opening::open_predictions(&request.engine.db, &request.guild_id, asked).await?;
    Ok(match opened {
        Ok(bet) => json!({ "betId": bet.id, "channelId": bet.channel_id }),
        Err(why) => json!({ "refused": match why {
            NoPredictions::Disabled => "disabled",
            NoPredictions::Sides => "sides",
            NoPredictions::NoChannel => "no-channel",
            NoPredictions::PublishFailed => "publish-failed",
        } }),
    })
}

/// The place of a side, or its name.
#[derive(Deserialize)]
#[serde(untagged)]
enum Side {
    At(i32),
    Named(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settled<'a> {
    bet_id: &'a str,
    side: Side,
}

/// By the outcome of a match: without a loser, the stakes go back.
pub async fn settle_predictions(request: &Request) -> Result<Value, Failed> {
    let asked: Settled<'_> = read(request)?;
    let Side::At(position) = asked.side else {
        return Err(Failed::Undelivered("demande sur un pari illisible"));
    };
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let data_id = data_server(db, guild_id).await;
    let place = Place {
        guild_id,
        data_id: &data_id,
        bet_id: asked.bet_id,
    };
    let lang = spoken_on(db, guild_id).await;
    verdict::settle_predictions(db, place, position, lang).await?;
    Ok(Value::Null)
}

/// Answers `refused`, why it couldn't be done, when it couldn't.
fn answered<T>(done: Result<T, Stopped>) -> Result<Value, Failed> {
    match done {
        Ok(_) => Ok(Value::Null),
        Err(Stopped::Said(why)) => Ok(json!({ "refused": why })),
        Err(Stopped::Database(error)) => Err(error.into()),
    }
}

pub async fn settle(request: &Request) -> Result<Value, Failed> {
    let asked: Settled<'_> = read(request)?;
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let data_id = data_server(db, guild_id).await;
    let place = Place {
        guild_id,
        data_id: &data_id,
        bet_id: asked.bet_id,
    };
    let winning = match &asked.side {
        Side::At(position) => Winning::At(*position),
        Side::Named(name) => Winning::Named(name),
    };
    let lang = spoken_on(db, guild_id).await;
    answered(verdict::settle(db, place, winning, None, lang).await)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Voided<'a> {
    bet_id: &'a str,
}

pub async fn void(request: &Request) -> Result<Value, Failed> {
    let asked: Voided<'_> = read(request)?;
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let data_id = data_server(db, guild_id).await;
    let place = Place {
        guild_id,
        data_id: &data_id,
        bet_id: asked.bet_id,
    };
    let lang = spoken_on(db, guild_id).await;
    answered(verdict::void(db, place, None, "refunded", lang).await)
}
