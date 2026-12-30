//! What the staff asks the author of an appeal, and what they answer.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    contest_notice::page_of,
    decisions::{open_appeal, refused},
    member_messages::{About, Sender},
    staff_message::{is_open, refresh},
};
use crate::{applied_sanctions::Person, bot_texts::said};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::{format::iso_date, sent_values::cut_text};
use entities_sanctions::ban_appeal::{ActiveModel, BanAppealStatus, Entity, Model};
use guild_core::network::data_server_of;

const LONGEST_QUESTION: usize = 1000;
const LONGEST_ANSWER: usize = 2000;

/// Asks the member `question`, which isn't empty. The appeal waits for their answer.
pub async fn ask(
    db: &ADb,
    guild_id: &str,
    appeal_id: &str,
    question: &str,
    by: &Person,
) -> Result<Model, Failure> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    open_appeal(db, &data_id, appeal_id).await?;
    let question = cut_text(question.trim(), LONGEST_QUESTION);
    let message = json!({
        "author": "staff",
        "authorTag": by.tag,
        "authorId": by.id,
        "content": question,
        "createdAt": iso_date(&now()),
    });
    let transaction = db.begin().await?;
    let appeal = held(&transaction, appeal_id).await?;
    let appeal = appeal.filter(|appeal| is_open(&appeal.status));
    let appeal = appeal.ok_or_else(|| refused("y6_appeal_already_decided"))?;
    let asked = ActiveModel {
        id: Set(appeal.id),
        status: Set(BanAppealStatus::NeedsInfo),
        info_request: Set(Some(question.to_string())),
        info_response: Set(None),
        info_requested_at: Set(Some(now())),
        messages: Set(with(appeal.messages, message)),
        ..Default::default()
    };
    let asked = asked.update(&transaction).await?;
    transaction.commit().await?;

    let sender = Sender::of(db, guild_id).await;
    let about = [
        ("server", sender.name.as_str()),
        ("question", question),
        ("url", &page_of(guild_id)),
    ];
    let message = said(sender.lang, "y6_appeal_info_dm", &about);
    sender
        .write(db, &asked.user_id, About::Appeal, &message)
        .await;
    refresh(db, guild_id, &asked).await;
    Ok(asked)
}

/// Gives the staff the answer of the member, which isn't empty.
pub async fn answer(db: &ADb, guild_id: &str, user_id: &str, answer: &str) -> Result<(), Failure> {
    let nothing_asked = || Failure::refused(StatusCode::NOT_FOUND, &t("api.appeal_nothing_asked"));
    let data_id = data_server_of(db, guild_id, Entity).await;
    let waiting = search!(Entity =>
        GuildId eq data_id, UserId eq user_id, Status eq BanAppealStatus::NeedsInfo,
        desc CreatedAt)
    .first(db)
    .await?
    .ok_or_else(nothing_asked)?;
    let answer = cut_text(answer.trim(), LONGEST_ANSWER);
    let message = json!({
        "author": "user",
        "content": answer,
        "createdAt": iso_date(&now()),
    });
    let transaction = db.begin().await?;
    let appeal = held(&transaction, &waiting.id).await?;
    let appeal = appeal.filter(|appeal| appeal.status == BanAppealStatus::NeedsInfo);
    let appeal = appeal.ok_or_else(nothing_asked)?;
    let answered = ActiveModel {
        id: Set(appeal.id),
        status: Set(BanAppealStatus::Pending),
        info_response: Set(Some(answer.to_string())),
        messages: Set(with(appeal.messages, message)),
        ..Default::default()
    };
    let answered = answered.update(&transaction).await?;
    transaction.commit().await?;
    refresh(db, guild_id, &answered).await;
    Ok(())
}

/// The appeal, kept from any other change until the transaction ends.
async fn held(transaction: &DatabaseTransaction, id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(id)
        .lock_exclusive()
        .one(transaction)
        .await
}

fn with(messages: Value, message: Value) -> Value {
    let mut messages = match messages {
        Value::Array(messages) => messages,
        _ => Vec::new(),
    };
    messages.push(message);
    Value::Array(messages)
}
