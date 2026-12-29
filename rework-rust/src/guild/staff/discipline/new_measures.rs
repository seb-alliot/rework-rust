//! `POST /staff/warnings` and `POST /staff/blacklist`: warning a member of the staff,
//! and keeping someone out of it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    enter, record_write, refused,
    team::{member_sheet::ShownWarning, members::BlacklistEntry},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::date;
use guild_core::access::InGuild;
use guild_staff_file::{NewWarning, Team, blacklist, warn};

/// Who it is about and why.
struct Measure<'a> {
    member: &'a str,
    reason: &'a str,
}

impl<'a> Measure<'a> {
    fn in_body(sent: &'a Value) -> Result<Self, Failure> {
        let text = |name: &str| {
            let sent = sent.get(name).and_then(Value::as_str);
            sent.filter(|sent| !sent.is_empty())
        };
        match (text("staffUserId"), text("reason")) {
            (Some(member), Some(reason)) => Ok(Self { member, reason }),
            _ => {
                let why = "api.staff_discipline_incomplete";
                Err(refused(StatusCode::BAD_REQUEST, why))
            }
        }
    }
}

/// The date `name` of what is sent; `None` for a measure without end.
fn end_in(sent: &Value, name: &str) -> Result<Option<NaiveDateTime>, Failure> {
    match sent.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.is_empty() => Ok(None),
        Some(sent) => date(sent)
            .map(Some)
            .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.staff_date_invalid")),
    }
}

/// `POST /staff/warnings`: `{ staffUserId, reason, expiresAt? }`.
pub async fn add_warning(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let measure = Measure::in_body(&sent)?;
    let expires_at = end_in(&sent, "expiresAt")?;
    let team = Team::of(&engine, &member.guild_id).await;
    let new = NewWarning {
        member: measure.member,
        issuer_id: &member.session.user_id,
        reason: measure.reason,
        expires_at,
    };
    let warning = warn(&team, new).await?;

    let details = format!("Avertissement généré: {}", measure.reason);
    record_write(&engine, &member, "Avertissement staff", &details).await;
    let answer = json!({ "warning": ShownWarning::from(&warning) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `POST /staff/blacklist`: `{ staffUserId, reason, endDate? }`. Every account linked to
/// this one is kept out too.
pub async fn add_to_blacklist(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let measure = Measure::in_body(&sent)?;
    let ends_at = end_in(&sent, "endDate")?;
    let team = Team::of(&engine, &member.guild_id).await;
    let issuer_id = member.session.user_id.as_str();
    let entry = blacklist(&team, measure.member, issuer_id, measure.reason, ends_at).await?;

    let details = format!("Blacklist appliquée: {}", measure.reason);
    record_write(&engine, &member, "Blacklist staff", &details).await;
    let answer = json!({ "blacklist": BlacklistEntry::from(&entry) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}
