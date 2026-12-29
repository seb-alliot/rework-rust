//! `/staff/members`: putting someone in the staff, changing their grade, suspending
//! them and letting them go. Their Discord roles follow.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{enter, record_write, refused};
use base_web::{request::JsonBody, response::Failure};
use guild_core::{access::InGuild, staff_rows::StaffMember};
use guild_staff_file::{
    Known, NewMember, NewTrial, Team, add as add_to_staff, change_grade, open_trial, reinstate,
    remove, suspend,
};

#[derive(Deserialize)]
pub struct MemberInPath {
    pub user_id: String,
}

/// The text `name` of what is sent, `None` when it is empty or isn't one.
fn sent_text<'a>(sent: &'a Value, name: &str) -> Option<&'a str> {
    let sent = sent.get(name).and_then(Value::as_str);
    sent.filter(|sent| !sent.is_empty())
}

/// `POST /staff/members`: `{ userId, grade, userTag?, username?, displayName?,
/// avatarUrl?, createTestingPeriod? }`. A trial of two weeks starts with it, unless
/// `createTestingPeriod` says no.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let (Some(user_id), Some(grade)) = (sent_text(&sent, "userId"), sent_text(&sent, "grade"))
    else {
        let why = "api.staff_member_incomplete";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    };
    let team = Team::of(&engine, &member.guild_id).await;
    let known = |name: &str| sent_text(&sent, name).map(str::to_string);
    let new = NewMember {
        user_id,
        grade,
        known: Known {
            tag: known("userTag"),
            username: known("username"),
            display_name: known("displayName"),
            avatar_url: known("avatarUrl"),
        },
        place: None,
    };
    let added = add_to_staff(&team, new).await?;
    let is_on_trial = sent.get("createTestingPeriod") != Some(&Value::Bool(false));
    if is_on_trial {
        let trial = NewTrial {
            member: &added.id,
            mentor: None,
            days: NewTrial::USUAL_DAYS,
            target_grade: Some(grade),
            pole_id: None,
            unlocks: None,
            is_only_one: false,
        };
        open_trial(&team, trial).await?;
    }

    let name = sent_text(&sent, "username").unwrap_or(user_id);
    let trial = if is_on_trial { "OUI" } else { "NON" };
    let details = format!("Nouveau membre staff: {name} ({grade}) (Tutorat: {trial})");
    record_write(&engine, &member, "Ajout membre staff", &details).await;
    let answer = json!({ "member": StaffMember::from(&added) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /staff/members/{user_id}`: `{ grade? }`, or `{ action, reason? }` with
/// `suspend`, `unsuspend` or `remove`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;
    let actor_id = member.session.user_id.as_str();

    if let Some(grade) = sent_text(&sent, "grade") {
        change_grade(&team, &user_id, grade).await?;
        let details = format!("Grade changé pour {user_id}: {grade}");
        record_write(&engine, &member, "Changement de grade staff", &details).await;
    }
    match sent_text(&sent, "action") {
        Some("suspend") => {
            let reason = sent_text(&sent, "reason");
            suspend(&team, &user_id, reason, actor_id).await?;
            let why = reason.map(|reason| format!(" (Raison: {reason})"));
            let why = why.unwrap_or_default();
            let details = format!("Membre staff suspendu: {user_id}{why}");
            record_write(&engine, &member, "Suspension membre staff", &details).await;
        }
        Some("unsuspend") => {
            reinstate(&team, &user_id, actor_id).await?;
            let details = format!("Suspension levée pour: {user_id}");
            record_write(&engine, &member, "Réintégration membre staff", &details).await;
        }
        Some("remove") => {
            remove(&team, &user_id).await?;
            let details = format!("Membre staff retiré: {user_id}");
            record_write(&engine, &member, "Retrait member staff", &details).await;
        }
        _ => {}
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
