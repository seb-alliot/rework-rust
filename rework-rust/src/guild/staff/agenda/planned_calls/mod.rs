//! `POST /calls`: planning a call of the staff, in a channel already there or in one made
//! for those invited, who are told.
// Bot: routes/dashboard/leadership/calls.ts and staffLeadershipService.ts, `createCall`.
pub mod changes;
mod invited;
mod own_channel;

use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{call_rights::enter_to_plan, calls::CallInFull, clock_of_server};
use crate::{record_write, refused};
use base_bot::told::live_updates::{self, tell_pages};
use base_discord::server_content::{channel_changes, channels::is_of_server};
use base_scheduling::written_dates;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date_in, text};
use entities_team::{
    staff_call as call, staff_call::CallStatus, staff_call_invitee as invitee, staff_member,
};
use guild_core::{
    access::Own,
    language,
    network::{data_server, data_server_of},
};
use guild_staff_file::stopped;
use member_notifications::{
    kinds::{CALL_SCHEDULED, Severity},
    sending::{Notice, Ways, send_to_each},
};

/// The call takes place in a channel made for it.
const CREATE_NEW: &str = "CREATE_NEW";

/// A call to plan.
pub(super) struct NewCall<'a> {
    pub author_id: &'a str,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub starts_at: NaiveDateTime,
    /// `CREATE_NEW` or `EXISTING`.
    pub channel_mode: &'a str,
    /// `VOICE`, `STAGE` or `THREAD`, for a new channel.
    pub channel_type: Option<&'a str>,
    pub channel_id: Option<&'a str>,
    pub is_temporary: bool,
    /// By line of the staff, or by Discord account.
    pub invited: Vec<&'a str>,
}

/// A call with the lines of the staff it names.
pub(super) struct Planned {
    call: call::Model,
    invitees: Vec<invitee::Model>,
    staff: HashMap<String, staff_member::Model>,
}

#[derive(Serialize)]
struct CallAnswer<'a> {
    call: CallInFull<'a>,
}

impl Planned {
    fn shown(&self) -> CallAnswer<'_> {
        CallAnswer {
            call: CallInFull::of(&self.call, &self.invitees, &self.staff),
        }
    }
}

/// The texts of a list sent, without the empty ones.
fn texts_in(list: Option<&Value>) -> Vec<&str> {
    let sent = list.and_then(Value::as_array).into_iter().flatten();
    sent.filter_map(Value::as_str)
        .filter(|said| !said.is_empty())
        .collect()
}

/// `{ title, description?, scheduledAt, channelMode, channelType?, discordChannelId?,
/// isTempChannel?, inviteeUserIds? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let wrong = |key: &str| refused(StatusCode::BAD_REQUEST, key);
    let named = |key: &str| Some(text(sent.get(key))).filter(|said| !said.is_empty());
    let (Some(title), Some(start), Some(channel_mode)) =
        (named("title"), named("scheduledAt"), named("channelMode"))
    else {
        return Err(wrong("api.call_incomplete"));
    };
    let starts_at = date_in(start).ok_or_else(|| wrong("api.call_date_invalid"))?;
    enter_to_plan(db, &member).await?;
    let new = NewCall {
        author_id: &member.session.user_id,
        title,
        description: named("description"),
        starts_at,
        channel_mode,
        channel_type: named("channelType"),
        channel_id: named("discordChannelId"),
        is_temporary: sent.get("isTempChannel") != Some(&Value::Bool(false)),
        invited: texts_in(sent.get("inviteeUserIds")),
    };
    let planned = plan(&engine, &member.guild_id, new).await?;

    let zone = clock_of_server(db, &member.guild_id).await?;
    let when = written_dates::short(starts_at, zone, "fr");
    let details = format!("Appel \"{title}\" planifié pour le {when}");
    record_write(&engine, &member, "Création appel", &details).await;
    tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok((StatusCode::CREATED, Json(planned.shown())).into_response())
}

/// Plans a call, whoever asks: a poll that closes does too.
pub(super) async fn plan(
    engine: &AEngine,
    guild_id: &str,
    new: NewCall<'_>,
) -> Result<Planned, Failure> {
    let db = &engine.db;
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let creator = search!(staff_member::Entity =>
        GuildId eq staff_data_id, UserId eq new.author_id, asc CreatedAt)
    .first(db)
    .await?
    .ok_or_else(|| stopped("api.staff_task_creator_not_staff"))?;
    if let Some(channel_id) = new.channel_id
        && !is_of_server(channel_id, guild_id).await?
    {
        return Err(refused(StatusCode::BAD_REQUEST, "api.choice_not_on_server"));
    }
    let invited = invited::lines_of(db, guild_id, &new.invited).await?;

    let made = match new.channel_type.filter(|_| new.channel_mode == CREATE_NEW) {
        Some(kind) => Some(own_channel::open(db, guild_id, &new, kind, &invited).await?),
        None => None,
    };
    let row = call::ActiveModel {
        guild_id: Set(data_server(db, guild_id).await),
        title: Set(new.title.to_string()),
        description: Set(new.description.map(str::to_string)),
        scheduled_at: Set(new.starts_at),
        status: Set(CallStatus::Scheduled),
        creator_id: Set(creator.id.clone()),
        channel_mode: Set(new.channel_mode.to_string()),
        channel_type: Set(new.channel_type.map(str::to_string)),
        discord_channel_id: Set(made.clone().or_else(|| new.channel_id.map(str::to_string))),
        is_temp_channel: Set(new.is_temporary),
        ..Default::default()
    };
    let (call, invitees) = match write(db, row, &invited).await {
        Ok(written) => written,
        Err(error) => {
            if let Some(channel_id) = made
                && let Err(error) = channel_changes::remove(&channel_id, "").await
            {
                tracing::warn!(%error, channel_id, "salon d'un appel abandonné non retiré");
            }
            return Err(error.into());
        }
    };

    if let Err(error) = tell_invited(db, guild_id, &call, &invited).await {
        tracing::warn!(%error, call_id = call.id, "invités d'un appel non prévenus");
    }
    let people = invited.into_iter().chain([creator]);
    Ok(Planned {
        call,
        invitees,
        staff: people.map(|line| (line.id.clone(), line)).collect(),
    })
}

/// The call and who is invited, or neither.
async fn write(
    db: &ADb,
    row: call::ActiveModel,
    invited: &[staff_member::Model],
) -> Result<(call::Model, Vec<invitee::Model>), DbErr> {
    let transaction = db.begin().await?;
    let call = row.insert(&transaction).await?;
    let invitees = invited::invite(&transaction, &call.id, invited).await?;
    transaction.commit().await?;
    Ok((call, invitees))
}

async fn tell_invited(
    db: &ADb,
    guild_id: &str,
    call: &call::Model,
    invited: &[staff_member::Model],
) -> Result<(), DbErr> {
    let lang = language::spoken_on(db, guild_id).await;
    let zone = clock_of_server(db, guild_id).await?;
    let title = lang.get("bot.y6_staff_call_title");
    let message = lang
        .get("bot.y6_staff_call_message")
        .replace("{title}", &call.title)
        .replace(
            "{time}",
            &written_dates::short(call.scheduled_at, zone, lang.code()),
        );
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &CALL_SCHEDULED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some("/planning"),
        actor_id: None,
        data: None,
    };
    let invited: Vec<&str> = invited.iter().map(|line| line.user_id.as_str()).collect();
    send_to_each(db, invited, &notice, Ways::default).await;
    Ok(())
}
