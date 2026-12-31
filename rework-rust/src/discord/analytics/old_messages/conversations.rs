//! Who answered and mentioned whom in the old messages, and after how long: they are read
//! in the order they were sent, as the turns follow each other. Those still open at the end
//! aren't counted: their answer may have come since.
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::{Condition, DerivePartialModel},
};

use super::{
    servers::messages,
    status::{Reading, State, Status},
};
use crate::{
    conversations::turns::{EndedTurn, Turn, Turns},
    members::bots,
    waiting::{Moment, Waiting},
};
use base_bot::presence;
use base_discord::server_content::server::{self, Server};
use base_writing::{format::iso_date, sent_values::date_in};
use entities_measures::message_log::{self, Column};

const PART: u64 = 1000;
const PAUSE: Duration = Duration::from_millis(250);
/// Twice as long as a turn stays open: read again to know which were, when the reading was
/// stopped.
const READ_AGAIN: TimeDelta = TimeDelta::hours(12);

#[derive(DerivePartialModel)]
#[sea_orm(entity = "message_log::Entity")]
struct OldMessage {
    id: String,
    channel_id: String,
    author_id: String,
    mentioned_user_ids: Option<Vec<String>>,
    replied_to_author_id: Option<String>,
    created_at: NaiveDateTime,
}

/// The last message read: several may have been sent at once.
struct Cursor {
    at: NaiveDateTime,
    id: String,
}

impl Cursor {
    /// Where the reading was stopped, if it was begun.
    fn of(status: &Status) -> Option<Self> {
        let at = status.cursor_at.as_deref().and_then(date_in)?;
        let id = status.cursor_id.clone()?;
        Some(Self { at, id })
    }
}

/// The next messages, in the order they were sent.
async fn read_part(
    db: &ADb,
    guild_id: &str,
    cutoff: NaiveDateTime,
    after: Option<&Cursor>,
) -> Result<Vec<OldMessage>, DbErr> {
    let mut part = messages(guild_id, cutoff);
    if let Some(Cursor { at, id }) = after {
        let at_once = Condition::all()
            .add(Column::CreatedAt.eq(*at))
            .add(Column::Id.gt(id));
        let is_after = Condition::any().add(Column::CreatedAt.gt(*at)).add(at_once);
        part = part.filter(is_after);
    }
    part.order_by_asc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .limit(PART)
        .into_partial_model()
        .all(db)
        .await
}

/// Goes on from `next`, which was just written.
pub(super) async fn read(
    engine: &AEngine,
    reading: &mut Reading<'_>,
    cutoff: NaiveDateTime,
    mut next: Status,
) -> Result<(), DbErr> {
    let (db, guild_id) = (reading.db, reading.guild_id);
    let Ok(guild) = guild_id.parse::<u64>() else {
        return Ok(());
    };
    let mut cursor = Cursor::of(&next);
    let mut turns = Turns::default();
    if let Some(cursor) = &cursor {
        // Without it, threads would be taken for channels.
        let Ok(server) = server::server(guild_id).await else {
            return Ok(());
        };
        let Some(server) = &*server else {
            return Ok(());
        };
        turns = open_at(db, (guild_id, guild), cursor, server).await?;
    }
    loop {
        if presence::is_blocked() {
            return Ok(());
        }
        let part = read_part(db, guild_id, cutoff, cursor.as_ref()).await?;
        let is_last = (part.len() as u64) < PART;
        let mut counted = Waiting::default();
        if let Some(last) = part.last() {
            let Ok(server) = server::server(guild_id).await else {
                return Ok(());
            };
            let Some(server) = &*server else {
                return Ok(());
            };
            let bots = bots_among(engine, guild_id, &part).await;
            for message in &part {
                if let Some(ended) = speak(&mut turns, guild, message, server) {
                    counted.add_turn(ended);
                }
                add_exchanges(&mut counted, guild, message, &bots);
            }
            for ended in turns.end_old(millis(last.created_at)) {
                counted.add_turn(ended);
            }
            next.cursor_at = Some(iso_date(&last.created_at));
            next.cursor_id = Some(last.id.clone());
            let processed = next.processed_messages.unwrap_or(0);
            next.processed_messages = Some(processed + part.len() as i64);
            cursor = Some(Cursor {
                at: last.created_at,
                id: last.id.clone(),
            });
        }
        if is_last {
            next = next.ended(State::Completed);
        }
        if !reading.move_to(next.clone(), counted).await? {
            return Ok(());
        }
        if is_last {
            let processed = next.processed_messages;
            tracing::info!(
                processed,
                guild_id,
                "conversations des anciens messages lues"
            );
            return Ok(());
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// The turns that were open when the reading was stopped after `last`: what they ended
/// before is counted already.
async fn open_at(
    db: &ADb,
    (guild_id, guild): (&str, u64),
    last: &Cursor,
    server: &Server,
) -> Result<Turns, DbErr> {
    let mut turns = Turns::default();
    let mut cursor = Cursor {
        at: last.at - READ_AGAIN,
        id: String::new(),
    };
    // Those sent just when `last` was are sorted out below.
    let end = last.at + TimeDelta::milliseconds(1);
    loop {
        let part = read_part(db, guild_id, end, Some(&cursor)).await?;
        let read = part.iter();
        let read =
            read.take_while(|message| (message.created_at, &message.id) <= (last.at, &last.id));
        for message in read {
            speak(&mut turns, guild, message, server);
        }
        match part.last() {
            Some(message) if part.len() as u64 == PART => {
                cursor = Cursor {
                    at: message.created_at,
                    id: message.id.clone(),
                };
            }
            _ => break,
        }
    }
    turns.end_old(millis(last.at));
    Ok(turns)
}

fn millis(date: NaiveDateTime) -> i64 {
    date.and_utc().timestamp_millis()
}

fn speak(
    turns: &mut Turns,
    guild: u64,
    message: &OldMessage,
    server: &Server,
) -> Option<EndedTurn> {
    let place = message.channel_id.parse::<u64>().ok()?;
    let turn = Turn {
        guild,
        channel: server.channel_around(&message.channel_id).parse().ok()?,
        author: message.author_id.parse().ok()?,
        at: millis(message.created_at),
    };
    turns.speak(place, turn)
}

/// The bots answered or mentioned: what is said to them isn't counted.
async fn bots_among(engine: &AEngine, guild_id: &str, part: &[OldMessage]) -> HashSet<u64> {
    let named = part.iter().flat_map(|message| {
        let mentioned = message.mentioned_user_ids.iter().flatten();
        mentioned.chain(&message.replied_to_author_id)
    });
    let named: HashSet<u64> = named.filter_map(|id| id.parse().ok()).collect();
    let mut found = HashSet::new();
    for id in named {
        if bots::is_one(engine, guild_id, id).await {
            found.insert(id);
        }
    }
    found
}

fn add_exchanges(counted: &mut Waiting, guild: u64, message: &OldMessage, bots: &HashSet<u64>) {
    let Ok(author) = message.author_id.parse::<u64>() else {
        return;
    };
    let moment = Moment::at(message.created_at);
    let is_told = |id: &u64| *id != author && !bots.contains(id);
    let answered = message.replied_to_author_id.as_deref();
    let answered = answered.and_then(|id| id.parse::<u64>().ok());
    if let Some(answered) = answered.filter(is_told) {
        counted
            .exchange_day(guild, (author, answered), moment)
            .replies += 1;
    }
    let mentioned = message.mentioned_user_ids.iter().flatten();
    for mentioned in mentioned.filter_map(|id| id.parse::<u64>().ok()) {
        // Discord mentions who is answered by itself: this was counted as an answer.
        if is_told(&mentioned) && Some(mentioned) != answered {
            counted
                .exchange_day(guild, (author, mentioned), moment)
                .mentions += 1;
        }
    }
}
