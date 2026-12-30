//! `POST /staff/polls`: asking the staff to vote.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use runique::sea_orm::TransactionTrait;

use super::polls::{shown, staff_line};
use crate::{enter, record_write, refused};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date, is_truthy, text};
use entities_team::{staff_member, staff_poll as poll, staff_poll_option as option};
use guild_core::{
    access::InGuild,
    language,
    network::{data_server, data_server_of},
};
use member_notifications::{
    kinds::{POLL_CREATED, Severity},
    sending::{Notice, Ways, send_to_each},
};

/// `{ title, description?, options, closesAt?, isAnonymous? }`. For administrators who
/// are in the staff.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let title = text(sent.get("title"));
    let options: Vec<&str> = sent
        .get("options")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|option| text(Some(option)))
        .filter(|option| !option.is_empty())
        .collect();
    if title.is_empty() || options.len() < 2 {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.staff_poll_incomplete",
        ));
    }
    let closes_at = match sent.get("closesAt").filter(|end| is_truthy(end)) {
        Some(end) => {
            let end = date(end);
            let why = "api.staff_date_invalid";
            Some(end.ok_or_else(|| refused(StatusCode::BAD_REQUEST, why))?)
        }
        None => None,
    };
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let author = staff_line(db, &staff_data_id, &member.session.user_id).await?;
    let Some(author) = author else {
        let why = "api.staff_poll_author_not_staff";
        return Err(refused(StatusCode::FORBIDDEN, why));
    };

    let transaction = db.begin().await?;
    let poll = poll::ActiveModel {
        guild_id: Set(data_server(db, &member.guild_id).await),
        author_user_id: Set(author),
        title: Set(title.to_string()),
        description: Set(Some(text(sent.get("description")).to_string())),
        is_anonymous: Set(sent.get("isAnonymous") != Some(&Value::Bool(false))),
        closes_at: Set(closes_at),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    let rows = (0..)
        .zip(&options)
        .map(|(place, option)| option::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            poll_id: Set(poll.id.clone()),
            text: Set((*option).to_string()),
            sort_order: Set(place),
        });
    let options = option::Entity::insert_many(rows)
        .exec_with_returning(&transaction)
        .await?;
    transaction.commit().await?;

    if let Err(error) = tell_staff(&engine, &member.guild_id, &poll).await {
        tracing::warn!(%error, "sondage du staff non annoncé");
    }
    let details = format!("Sondage créé: {}", poll.title);
    record_write(&engine, &member, "Création sondage staff", &details).await;
    let options: Vec<&option::Model> = options.iter().collect();
    let answer = json!({ "poll": shown(&poll, &options, &[], &HashMap::new()) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

async fn tell_staff(engine: &AEngine, guild_id: &str, poll: &poll::Model) -> Result<(), DbErr> {
    let db = &engine.db;
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff: Vec<String> = search!(staff_member::Entity => GuildId eq staff_data_id)
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    let lang = language::spoken_on(db, guild_id).await;
    let title = lang.get("bot.y6_staff_poll_title");
    let message = lang.get("bot.y6_staff_poll_message");
    let message = message.replace("{title}", &poll.title);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &POLL_CREATED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some("/staff-management/polls"),
        actor_id: None,
        data: Some(json!({ "pollId": poll.id })),
    };
    let staff = staff.iter().map(String::as_str);
    send_to_each(db, staff, &notice, Ways::default).await;
    Ok(())
}
