//! The button to wish a happy birthday: one wish for each member and announcement.
use runique::{prelude::*, sea_orm::TryInsertResult};

use super::{
    answers::{celebrating_server, tell},
    counters::counted_again,
};
use base_database::db::now;
use base_discord::requests::messages::{Mentions, Message};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use entities_community_life::{birthday_announcement as announcement, birthday_wish as wish};

pub async fn wish(call: &ComponentCall) -> Result<(), Failed> {
    if celebrating_server(call).await?.is_none() {
        return Ok(());
    }
    let (db, lang) = (&call.engine.db, call.lang);
    let Some(message) = &call.message else {
        return tell(call, said(lang, "bday_wish_closed")).await;
    };
    let message_id = message.id.to_string();
    let announced = search!(announcement::Entity => MessageId eq message_id.as_str())
        .first(db)
        .await?;
    let Some(announced) = announced else {
        return tell(call, said(lang, "bday_wish_closed")).await;
    };
    let celebrated = announced.user_ids.unwrap_or_default();
    if celebrated.contains(&call.user_id) {
        return tell(call, said(lang, "bday_wish_self")).await;
    }
    if !add(db, &message_id, &call.user_id).await? {
        return tell(call, said(lang, "bday_wish_already")).await;
    }

    // The celebrated member reads on the button how many wished it.
    let Some(parts) = counted_again(db, message, lang).await? else {
        return call.update_later().await;
    };
    let users = Mentions::Only {
        users: celebrated,
        roles: Vec::new(),
    };
    call.update(Message::components(parts).notifying(users))
        .await
}

/// `false` when the member already wished it: of two clicks at once, only one counts.
async fn add(db: &ADb, message_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let added = wish::Entity::insert_many([wish::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        message_id: Set(message_id.to_string()),
        wisher_id: Set(user_id.to_string()),
        created_at: Set(now()),
    }])
    .on_conflict_do_nothing_on([wish::Column::MessageId, wish::Column::WisherId])
    .exec_without_returning(db)
    .await?;
    Ok(matches!(added, TryInsertResult::Inserted(rows) if rows > 0))
}
