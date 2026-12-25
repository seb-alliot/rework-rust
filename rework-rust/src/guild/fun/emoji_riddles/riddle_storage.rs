//! The riddles in the database, and their checks.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};
use sea_orm::DatabaseTransaction;

use super::{refused, told};
use crate::{formulaires::EmojiRiddle, note};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::sent_values::text;
use entities_community_life::{
    fun_emoji_riddle::{Column, Entity},
    fun_game_state as games,
};
use form_shared::why_refused;
use guild_core::access::InGuild;

const MOST_RIDDLES: usize = 200;

pub(super) struct Riddle {
    pub(super) id: String,
    pub(super) emojis: String,
    pub(super) answers: Vec<String>,
}

/// What the staff wrote: the emojis, and the answers they accept.
pub(super) struct Written {
    pub(super) emojis: String,
    pub(super) answers: Vec<String>,
}

/// The riddles of the server, the oldest first.
pub(super) async fn of_server(db: &ADb, data_id: &str) -> Result<Vec<Riddle>, DbErr> {
    let riddles: Vec<(String, String, Option<Vec<String>>)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Emojis, Column::Answers])
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    Ok(riddles
        .into_iter()
        .map(|(id, emojis, answers)| Riddle {
            id,
            emojis,
            answers: answers.unwrap_or_default(),
        })
        .collect())
}

pub(super) fn riddle_as_json(id: &str, emojis: &str, answers: &[String]) -> Value {
    json!({ "id": id, "emojis": emojis, "answers": answers })
}

pub(super) fn read_riddle(body: &Value) -> Result<Written, Failure> {
    let bad = |why: String| Failure::refused(StatusCode::BAD_REQUEST, &why);
    let emojis = text(body.get("emojis"));
    EmojiRiddle::check_emojis(emojis).map_err(bad)?;
    let sent = body.get("answers").and_then(Value::as_array);
    let sent = sent.into_iter().flatten().filter_map(Value::as_str);
    Ok(Written {
        emojis: emojis.to_string(),
        answers: EmojiRiddle::accepted(sent).map_err(bad)?,
    })
}

/// The bot tells the riddle under way by its emojis: two can't have the same.
fn check_is_new(emojis: &str, others: &[Riddle], id: Option<&str>) -> Result<(), Failure> {
    let is_taken = others
        .iter()
        .any(|other| other.emojis == emojis && Some(other.id.as_str()) != id);
    if is_taken {
        Err(refused(StatusCode::CONFLICT, "api.riddle_exists"))
    } else {
        Ok(())
    }
}

/// Refuses a riddle more than the server can have, or one it has.
pub(super) fn check_has_room(emojis: &str, others: &[Riddle]) -> Result<(), Failure> {
    check_is_new(emojis, others, None)?;
    if others.len() < MOST_RIDDLES {
        return Ok(());
    }
    let why = tf("api.riddle_too_many", &[&MOST_RIDDLES.to_string()]);
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// The riddle `id` among `riddles`, which may take the emojis `emojis`.
pub(super) fn former<'a>(
    riddles: &'a [Riddle],
    id: &str,
    emojis: &str,
) -> Result<&'a Riddle, Failure> {
    let former = riddles.iter().find(|known| known.id == id);
    let former = former.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.riddle_not_found"))?;
    check_is_new(emojis, riddles, Some(id))?;
    Ok(former)
}

/// Gives the riddle under way its new answers at once, not its emojis: the channel
/// already shows the former ones. A given riddle may have the same emojis, hence the
/// answers in the filter.
pub(super) async fn change_under_way(
    transaction: &DatabaseTransaction,
    data_id: &str,
    former: &Riddle,
    answers: &[String],
) -> Result<(), Failure> {
    let former_answers = serde_json::to_string(&former.answers)?;
    let answers = serde_json::to_string(answers)?;
    games::Entity::update_many()
        .col_expr(games::Column::EmojiRiddleAnswer, Expr::value(answers))
        .filter(games::Column::GuildId.eq(data_id))
        .filter(games::Column::EmojiRiddleEmojis.eq(former.emojis.as_str()))
        .filter(games::Column::EmojiRiddleAnswer.eq(former_answers))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Tells the journal that `riddle` is saved, and the bot to read it again.
pub(super) async fn record_saved_riddle(
    engine: &AEngine,
    member: &InGuild,
    action: &str,
    riddle: &Written,
) {
    note(&engine.db, member, action, &told(riddle)).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

impl Written {
    pub(super) fn of(form: &EmojiRiddle) -> Self {
        Self {
            emojis: form.emojis(),
            answers: form.answers(),
        }
    }
}

pub(super) async fn valid(
    sent: EmojiRiddle,
    request: &Page,
) -> Result<ValidationForm<EmojiRiddle>, Failure> {
    let form = ValidationForm::try_form(sent, request).await;
    form.map_err(|form| why_refused(form.forms()))
}
