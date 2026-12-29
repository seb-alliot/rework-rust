//! `/api/user/me/birthdays`: the date a member gave a server for their
//! birthday. Nobody else can give it: the member is the one signed in.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::member_space::{OfferedServer, offered, offered_among};
use crate::network::data_server;
use base_auth::signed_in::SignedIn;
use base_database::db::{create_or_change, now, set_if_present};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_community_life::{birthday_config as settings, member_birthday as birthday};
use entities_servers::member_profile as profile;

const BIRTHDAYS: &str = "birthdays";

#[derive(Deserialize)]
pub struct ServerInPath {
    guild_id: String,
}

#[derive(Serialize)]
struct Answer {
    guilds: Vec<OfServer>,
}

#[derive(Serialize)]
struct OfServer {
    #[serde(flatten)]
    server: OfferedServer,
    birthday: Option<Date>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Date {
    day: i32,
    month: i32,
    show_in_calendar: bool,
}

/// `GET /api/user/me/birthdays`: the servers that celebrate birthdays, with the date
/// the member gave each.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = session.user_id.as_str();
    let joined: Vec<String> = search!(profile::Entity => UserId eq user_id, GuildLeftAt isnull)
        .into_select()
        .select_only()
        .column(profile::Column::GuildId)
        .into_tuple()
        .all(db)
        .await?;
    type Row = (String, i32, i32, bool);
    let (servers, dates) = tokio::try_join!(
        offered_among(&engine, user_id, joined, BIRTHDAYS),
        search!(birthday::Entity => UserId eq user_id)
            .into_select()
            .select_only()
            .columns([
                birthday::Column::GuildId,
                birthday::Column::Day,
                birthday::Column::Month,
                birthday::Column::ShowInCalendar,
            ])
            .into_tuple::<Row>()
            .all(db),
    )?;
    // A profile is kept on the server whose data the network shares, as the dates are.
    let dates: HashMap<String, Date> = dates
        .into_iter()
        .map(|(guild_id, day, month, show_in_calendar)| {
            let date = Date {
                day,
                month,
                show_in_calendar,
            };
            (guild_id, date)
        })
        .collect();
    let guilds = servers
        .into_iter()
        .map(|server| OfServer {
            birthday: dates.get(&server.guild_id).copied(),
            server,
        })
        .collect();
    Ok(Json(Answer { guilds }).into_response())
}

/// The day and the month sent; `None` for a day no year has. The 29th of February is one.
fn day_and_month(sent: &Value) -> Option<(i32, i32)> {
    let whole = |name: &str| {
        let sent = number(sent.get(name)).filter(|sent| sent.fract() == 0.0)?;
        (1.0..=31.0).contains(&sent).then_some(sent as i32)
    };
    let (day, month) = (whole("day")?, whole("month")?);
    const LEAP_YEAR: i32 = 2000;
    NaiveDate::from_ymd_opt(LEAP_YEAR, month as u32, day as u32)?;
    Some((day, month))
}

/// `PUT /api/user/me/birthdays/{guild_id}`: `{ day, month, showInCalendar? }`.
/// Without `showInCalendar`, what the member agreed to stays.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = session.user_id.as_str();
    if offered(db, user_id, &guild_id, BIRTHDAYS).await?.is_none() {
        let why = t("api.audit_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let Some((day, month)) = day_and_month(&sent) else {
        let why = t("api.birthday_date_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let agreed = sent.get("showInCalendar").and_then(Value::as_bool);
    let data_id = data_server(db, &guild_id).await;
    let transaction = db.begin().await?;
    let row = birthday::ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(user_id.to_string()),
        day: Set(day),
        month: Set(month),
        show_in_calendar: set_if_present(agreed),
        ..Default::default()
    };
    let key = [birthday::Column::GuildId, birthday::Column::UserId];
    let saved = create_or_change(&transaction, row, &key).await?;
    draw_calendar_again(&transaction, &guild_id).await?;
    transaction.commit().await?;
    let birthday = Date {
        day,
        month,
        show_in_calendar: saved.show_in_calendar,
    };
    Ok(Json(json!({ "birthday": birthday })).into_response())
}

/// Without its key, the bot posts the calendar again at its next pass.
async fn draw_calendar_again(
    transaction: &DatabaseTransaction,
    guild_id: &str,
) -> Result<(), DbErr> {
    settings::Entity::update_many()
        .col_expr(settings::Column::CalendarKey, Expr::value(None::<String>))
        .col_expr(settings::Column::UpdatedAt, Expr::value(now()))
        .filter(settings::Column::GuildId.eq(guild_id))
        .filter(settings::Column::CalendarChannelId.is_not_null())
        .exec(transaction)
        .await?;
    Ok(())
}

/// `DELETE /api/user/me/birthdays/{guild_id}`: the member takes their date
/// back, even from a server they left or where birthdays are off: the line
/// is their own. The server's calendar is drawn again without them.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &guild_id).await;
    let transaction = db.begin().await?;
    let removed = birthday::Entity::delete_many()
        .filter(birthday::Column::GuildId.eq(data_id.as_str()))
        .filter(birthday::Column::UserId.eq(session.user_id.as_str()))
        .exec(&transaction)
        .await?;
    if removed.rows_affected > 0 {
        draw_calendar_again(&transaction, &guild_id).await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
