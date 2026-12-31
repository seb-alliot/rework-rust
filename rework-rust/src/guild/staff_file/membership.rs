//! Entering the staff, changing grade, being suspended and leaving.
// Bot: staffManagementService.ts, `addStaffMember`, `updateStaffGrade`,
// `setStaffSuspension` and `removeStaffMember`.
use runique::prelude::*;

use super::{
    Team,
    discord_roles::{follow_grade_aside, take_back},
    gone,
    grade_history::{GradeChange, record},
    people::Known,
    rows::{write_line, write_pole_grade},
    stopped,
};
use base_database::db::{now, set_if_present};
use base_web::response::Failure;
use entities_team::{staff_member, staff_role as grade};
use guild_core::language;
use member_notifications::{
    kinds::{GRADE_CHANGED, Kind, SUSPENSION_CHANGED, Severity},
    sending::{Notice, Ways, send_or_log},
};

/// The grades whose order the bot knows whatever the server set up: it tells a
/// promotion from the opposite.
const KNOWN_ORDER: [&str; 7] = [
    "Modérateur",
    "Responsable",
    "Manager",
    "Admin",
    "Administrateur",
    "Direction",
    "Fondateur",
];

pub struct NewMember<'a> {
    pub user_id: &'a str,
    pub grade: &'a str,
    pub known: Known,
    /// The pole they enter, one of the server, and their grade there; `None` leaves it
    /// to the name of their main grade.
    pub place: Option<(&'a str, &'a str)>,
}

/// Puts someone in the staff, or gives them another grade when they already are in
/// it; it ends their suspension. Their Discord roles follow.
pub async fn add(team: &Team, new: NewMember<'_>) -> Result<staff_member::Model, Failure> {
    let known = new.known.completed(team, new.user_id).await;
    let line = staff_member::ActiveModel {
        grade: Set(new.grade.to_string()),
        user_tag: set_if_present(known.tag.map(Some)),
        username: set_if_present(known.username.map(Some)),
        display_name: set_if_present(known.display_name.map(Some)),
        avatar_url: set_if_present(known.avatar_url.map(Some)),
        suspended_at: Set(None),
        suspended_reason: Set(None),
        suspended_by_id: Set(None),
        ..Default::default()
    };
    let written = write_line(team, new.user_id, line).await?;

    let place = match new.place {
        Some((pole_id, grade)) => Some((pole_id.to_string(), grade.to_string())),
        None => place_of_grade(team, new.grade).await?,
    };
    if let Some((pole_id, grade)) = &place {
        let who = (written.id.as_str(), new.user_id);
        // The member is in the staff all the same.
        if let Err(error) = write_pole_grade(team, who, pole_id, grade).await {
            tracing::warn!(%error, "grade de pôle non écrit");
        }
    }
    let pole_id = place.as_ref().map(|(pole_id, _)| pole_id.as_str());
    follow_grade_aside(team, new.user_id, new.grade, pole_id);
    Ok(written)
}

/// The pole the grade `name` belongs to and the grade itself; `None` when it is in no
/// pole or when several have one of that name.
async fn place_of_grade(team: &Team, name: &str) -> Result<Option<(String, String)>, DbErr> {
    let pole_ids: Vec<Option<String>> = search!(grade::Entity =>
        GuildId eq team.data_id.as_str(), Enabled eq true, Name eq name.trim())
    .into_select()
    .select_only()
    .column(grade::Column::HierarchyId)
    .distinct()
    .into_tuple()
    .all(team.db())
    .await?;
    Ok(match pole_ids.as_slice() {
        [Some(pole_id)] => Some((pole_id.clone(), name.trim().to_string())),
        _ => None,
    })
}

pub async fn line_of(team: &Team, user_id: &str) -> Result<Option<staff_member::Model>, DbErr> {
    search!(staff_member::Entity => GuildId eq team.data_id.as_str(), UserId eq user_id)
        .first(team.db())
        .await
}

/// Gives a member of the staff another main grade, and tells them. Their Discord
/// roles follow.
pub async fn change_grade(
    team: &Team,
    user_id: &str,
    grade: &str,
) -> Result<staff_member::Model, Failure> {
    let before = line_of(team, user_id).await?.ok_or_else(gone)?;
    let changed = staff_member::ActiveModel {
        id: Set(before.id),
        grade: Set(grade.to_string()),
        current_role_started_at: Set(now()),
        ..Default::default()
    };
    let written = changed.update(team.db()).await?;
    let change = GradeChange {
        user_id,
        from: Some(&before.grade),
        to: Some(grade),
        pole_id: None,
    };
    record(team, change).await;
    follow_grade_aside(team, user_id, grade, None);
    if before.grade != grade {
        tell_new_grade(team, user_id, &before.grade, grade).await;
    }
    Ok(written)
}

async fn tell_new_grade(team: &Team, user_id: &str, before: &str, grade: &str) {
    let place = |name: &str| KNOWN_ORDER.iter().position(|known| *known == name);
    let (key, severity) = match (place(before), place(grade)) {
        (Some(before), Some(after)) if after > before => ("promo", Severity::Success),
        (Some(before), Some(after)) if after < before => ("demo", Severity::Warning),
        _ => ("grade", Severity::Info),
    };
    let lang = language::chosen(team.db(), &team.guild_id).await;
    let title = lang.get(&format!("bot.y4_staffMgmt_{key}_title"));
    let message = lang.get(&format!("bot.y4_staffMgmt_{key}_msg"));
    let message = message.replace("{grade}", grade);
    let notice = about_profile(team, user_id, &GRADE_CHANGED, (&title, &message), severity);
    send_or_log(team.db(), notice, Ways::default()).await;
}

/// A notice to the member about themselves, opened on their profile.
pub(crate) fn about_profile<'a>(
    team: &'a Team,
    user_id: &'a str,
    kind: &'static Kind,
    (title, message): (&'a str, &'a str),
    severity: Severity,
) -> Notice<'a> {
    Notice {
        guild_id: &team.guild_id,
        user_id,
        kind,
        title,
        message,
        severity,
        link: Some("/profile"),
        actor_id: None,
        data: None,
    }
}

/// Takes the Discord roles of a member of the staff, who keeps their line and their
/// grade. Asked again, only the reason changes.
pub async fn suspend(
    team: &Team,
    user_id: &str,
    reason: Option<&str>,
    actor_id: &str,
) -> Result<staff_member::Model, Failure> {
    let before = line_of(team, user_id).await?;
    let before = before.ok_or_else(|| stopped("api.staff_member_not_found"))?;
    let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());
    let changed = staff_member::ActiveModel {
        id: Set(before.id),
        suspended_at: Set(Some(before.suspended_at.unwrap_or_else(now))),
        suspended_reason: Set(reason.map(str::to_string)),
        suspended_by_id: Set(Some(actor_id.to_string())),
        ..Default::default()
    };
    let written = changed.update(team.db()).await?;
    take_back(team, &[user_id], false).await;

    if before.suspended_at.is_none() {
        let lang = language::chosen(team.db(), &team.guild_id).await;
        let why = reason.map(|reason| {
            let suffix = lang.get("bot.y4_staffMgmt_reason_suffix");
            suffix.replace("{reason}", reason)
        });
        let title = lang.get("bot.y4_staffMgmt_susp_title");
        let message = lang.get("bot.y4_staffMgmt_susp_msg");
        let message = message.replace("{reason}", why.as_deref().unwrap_or_default());
        tell_suspension(
            team,
            user_id,
            actor_id,
            (&title, &message),
            Severity::Warning,
        )
        .await;
    }
    Ok(written)
}

/// Ends the suspension: the member finds the Discord roles of their grade again.
pub async fn reinstate(
    team: &Team,
    user_id: &str,
    actor_id: &str,
) -> Result<staff_member::Model, Failure> {
    let before = line_of(team, user_id).await?;
    let before = before.ok_or_else(|| stopped("api.staff_member_not_found"))?;
    let changed = staff_member::ActiveModel {
        id: Set(before.id),
        suspended_at: Set(None),
        suspended_reason: Set(None),
        suspended_by_id: Set(None),
        ..Default::default()
    };
    let written = changed.update(team.db()).await?;
    follow_grade_aside(team, user_id, &written.grade, None);

    if before.suspended_at.is_some() {
        let lang = language::chosen(team.db(), &team.guild_id).await;
        let title = lang.get("bot.y4_staffMgmt_unsusp_title");
        let message = lang.get("bot.y4_staffMgmt_unsusp_msg");
        let message = message.replace("{grade}", &written.grade);
        tell_suspension(
            team,
            user_id,
            actor_id,
            (&title, &message),
            Severity::Success,
        )
        .await;
    }
    Ok(written)
}

async fn tell_suspension(
    team: &Team,
    user_id: &str,
    actor_id: &str,
    text: (&str, &str),
    severity: Severity,
) {
    let notice = Notice {
        actor_id: Some(actor_id),
        ..about_profile(team, user_id, &SUSPENSION_CHANGED, text, severity)
    };
    send_or_log(team.db(), notice, Ways::default()).await;
}

/// Takes a member out of the staff: their roles on Discord, then their line.
pub async fn remove(team: &Team, user_id: &str) -> Result<staff_member::Model, Failure> {
    let line = line_of(team, user_id).await?.ok_or_else(gone)?;
    take_back(team, &[user_id], true).await;
    staff_member::Entity::delete_by_id(line.id.as_str())
        .exec(team.db())
        .await?;
    let departure = GradeChange {
        user_id,
        from: Some(&line.grade),
        to: None,
        pole_id: None,
    };
    record(team, departure).await;
    Ok(line)
}
