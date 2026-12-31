//! `POST /absences`: a member of the staff declares when they are away, to whom they
//! chose. An administrator declares it for anyone.
// Bot: routes/dashboard/leadership/absences.ts and staffLeadershipService.ts, `createAbsence`.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    ABSENCES,
    announcement::{Declared, Relay, announce_in_channels, tell_colleagues},
    note, superiors, told,
    transitions::publish,
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date_in, is_truthy, text};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_member as staff,
};
use guild_core::{
    access::Own, features::sections::Sections, network::data_server, staff_rows::Absence,
};
use guild_staff_file::{Team, line_of, stopped};

/// The text for whoever chose a superior who can't receive their absence.
pub const BAD_RECIPIENT: &str = "bot.y6_staff_absence_bad_recipient";

/// What is declared, checked on its own.
struct Sent<'a> {
    user_id: &'a str,
    superior_id: &'a str,
    kind: &'a str,
    reason: &'a str,
    message: Option<&'a str>,
    starts_at: NaiveDateTime,
    ends_at: Option<NaiveDateTime>,
    notifies_on_mention: bool,
}

impl<'a> Sent<'a> {
    /// `my_id`: who is away when nobody is named.
    fn read(body: &'a Value, my_id: &'a str, is_admin: bool) -> Result<Self, Failure> {
        let wrong = |key: &str| Failure::wrong(key);
        let named = |key: &str| Some(text(body.get(key)).trim()).filter(|said| !said.is_empty());
        let user_id = named("staffUserId").unwrap_or(my_id);
        let (Some(kind), Some(start), Some(reason), Some(superior_id)) = (
            named("type"),
            named("startDate"),
            named("reason"),
            named("superiorUserId"),
        ) else {
            return Err(wrong("api.absence_incomplete"));
        };
        if !is_admin && user_id != my_id {
            return Err(Failure::because(
                StatusCode::FORBIDDEN,
                "api.absence_only_yours",
            ));
        }
        if user_id == superior_id {
            return Err(wrong("api.absence_superior_is_away"));
        }
        let invalid = || wrong("api.staff_date_invalid");
        let starts_at = date_in(start).ok_or_else(invalid)?;
        let ends_at = match named("endDate") {
            Some(end) => Some(date_in(end).ok_or_else(invalid)?),
            None => None,
        };
        if ends_at.is_some_and(|end| end < starts_at) {
            return Err(wrong("api.absence_ends_before"));
        }
        if ends_at.is_none() && !body.get("confirmIndefinite").is_some_and(is_truthy) {
            return Err(wrong("api.absence_endless_unconfirmed"));
        }
        Ok(Self {
            user_id,
            superior_id,
            kind,
            reason,
            message: body.get("message").and_then(Value::as_str),
            starts_at,
            ends_at,
            notifies_on_mention: body.get("notifyOnMention") == Some(&Value::Bool(true)),
        })
    }
}

pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, ABSENCES).await?;
    let my_id = member.session.user_id.as_str();
    let sent = Sent::read(&body, my_id, member.access.can_manage_settings())?;
    let guild_id = member.guild_id.as_str();
    let team = Team::of(&engine, guild_id).await;
    let (away, superior) = tokio::try_join!(
        line_of(&team, sent.user_id),
        line_of(&team, sent.superior_id)
    )?;
    let Some(away) = away else {
        return Err(Failure::unknown("api.absence_staff_not_found"));
    };
    let declaration = Declaration {
        away: &away,
        superior: superior.as_ref(),
        superior_id: sent.superior_id,
        kind: sent.kind,
        reason: sent.reason,
        message: sent.message,
        starts_at: sent.starts_at,
        ends_at: sent.ends_at,
        notifies_on_mention: sent.notifies_on_mention,
    };
    let Some(declared) = declare(&engine, guild_id, declaration).await? else {
        return Err(stopped(BAD_RECIPIENT));
    };

    let details = format!(
        "Absence {} créée pour {} ({})",
        declared.id, sent.user_id, sent.kind
    );
    note(db, &member, "Création absence", &details).await;
    let answer = json!({ "absence": Absence::from(&declared) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// An absence to declare, its dates and its words already checked.
pub struct Declaration<'a> {
    pub away: &'a staff::Model,
    /// The owner of the server isn't always in the staff.
    pub superior: Option<&'a staff::Model>,
    pub superior_id: &'a str,
    pub kind: &'a str,
    pub reason: &'a str,
    pub message: Option<&'a str>,
    pub starts_at: NaiveDateTime,
    /// `None` when nobody knows yet.
    pub ends_at: Option<NaiveDateTime>,
    pub notifies_on_mention: bool,
}

/// Writes the absence and tells those concerned. `None` when the superior chosen can't
/// receive it ([`BAD_RECIPIENT`]).
pub async fn declare(
    engine: &AEngine,
    guild_id: &str,
    asked: Declaration<'_>,
) -> Result<Option<absence::Model>, DbErr> {
    let db = &engine.db;
    let offered = superiors::candidates(db, guild_id, &asked.away.user_id).await?;
    if !offered.iter().any(|one| one.user_id == asked.superior_id) {
        return Ok(None);
    }

    let relay = Relay::of(db, guild_id).await?;
    let status = if relay.needs_approval() {
        AbsenceStatus::Pending
    } else {
        AbsenceStatus::Acknowledged
    };
    let declared = absence::ActiveModel {
        guild_id: Set(data_server(db, guild_id).await),
        staff_user_id: Set(asked.away.id.clone()),
        start_date: Set(asked.starts_at),
        end_date: Set(asked.ends_at),
        reason: Set(asked.reason.to_string()),
        kind: Set(asked.kind.to_string()),
        message: Set(asked.message.map(str::to_string)),
        is_indefinite: Set(asked.ends_at.is_none()),
        notify_on_mention: Set(asked.notifies_on_mention),
        superior_user_id: Set(Some(asked.superior_id.to_string())),
        superior_notified_at: Set(Some(now())),
        status: Set(status),
        ..Default::default()
    }
    .insert(db)
    .await?;

    told(engine, guild_id).await;
    publish(&declared, &asked.away.user_id, None);
    let told_of = Declared {
        guild_id,
        absence: &declared,
        away: asked.away,
        superior: asked.superior,
        superior_id: asked.superior_id,
    };
    announce_in_channels(db, &relay, &told_of).await;
    tell_colleagues(db, &relay, &told_of).await;
    Ok(Some(declared))
}
