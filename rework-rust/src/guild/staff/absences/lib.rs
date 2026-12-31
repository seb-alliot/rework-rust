//! `/api/dashboard/guilds/{guild_id}/absences`: the absences the staff
//! declared, what the planning shows around them, each member's calendar
//! link and the settings of the section.
mod announcement;
mod calendar;
mod decision;
mod deletion;
mod export;
mod extras;
pub mod formulaires;
mod ical_feed;
mod ical_link;
mod named_staff;
mod new_absence;
mod routes;
mod settings;
mod shown_absence;
mod superiors;
mod transitions;

pub use routes::routes;
use runique::prelude::*;

pub use self::{
    calendar::read as read_calendar,
    decision::{Changed, Decision, change, decide, tell_away},
    deletion::{erase, remove},
    export::read as read_export,
    extras::read as read_extras,
    ical_feed::read as read_ical_feed,
    ical_link::{read as read_ical_link, renew as renew_ical_link},
    new_absence::{BAD_RECIPIENT, Declaration, add, declare},
    settings::{read as read_settings, save_settings as write_settings, write_approval},
    superiors::read as read_superiors,
};
use base_bot::told::live_updates;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_team::{staff_absence as absence, staff_member};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::{data_server, data_server_of},
    staff_rows::{Absence, StaffMember, staff_by_id},
};

/// The module the absences belong to, and its section.
const ABSENCES: &str = "absences";

#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
}

/// Refuses a server where the module is off, and what the member may not do
/// in its section. Gives the sections as the member sees them.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<Sections, Failure> {
    let sections = Sections::of(db, member, ABSENCES).await?;
    let rights = sections.rights(ABSENCES);
    if member.access.can_manage_settings() {
        return Ok(sections);
    }
    match doing {
        Doing::Reading if !rights.can_view => Err(sections::closed(ABSENCES)),
        Doing::Writing if !rights.can_configure => Err(sections::admins_only()),
        _ => Ok(sections),
    }
}

/// Writes in the journal what was just done to the absences.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(db, member, "Staff Management", action, details).await;
}

/// The bot reads the server again, and the plannings open on it too.
async fn told(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    live_updates::tell_pages(guild_id, live_updates::PLANNING);
}

/// `GET /absences`: every absence of the staff, the latest start first, with
/// who is away and whom they told.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let absences = search!(absence::Entity => GuildId eq data_id.as_str(), desc StartDate)
        .all(db)
        .await?;

    let away = staff_by_id(
        db,
        absences
            .iter()
            .map(|absence| absence.staff_user_id.as_str()),
    );
    let superior_ids: HashSet<&str> = absences
        .iter()
        .filter_map(|absence| absence.superior_user_id.as_deref())
        .filter(|superior| !superior.is_empty())
        .collect();
    let superiors = async {
        if superior_ids.is_empty() {
            return Ok(Vec::new());
        }
        let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
        search!(
            staff_member::Entity => GuildId eq staff_data_id, UserId in (superior_ids)
        )
        .all(db)
        .await
    };
    let (mut away, mut superiors) = tokio::try_join!(away, superiors)?;

    away.values_mut().for_each(under_shown_name);
    superiors.iter_mut().for_each(under_shown_name);
    let superiors: HashMap<&str, &staff_member::Model> = superiors
        .iter()
        .rev()
        .map(|member| (member.user_id.as_str(), member))
        .collect();
    let absences = absences
        .iter()
        .map(|absence| {
            let superior = absence.superior_user_id.as_deref();
            let superior = superior.and_then(|superior| superiors.get(superior).copied());
            AbsenceInFull {
                absence: absence.into(),
                staff_member: away.get(&absence.staff_user_id).map(StaffMember::from),
                superior: superior.map(StaffMember::from),
            }
        })
        .collect();
    Ok(Json(AbsencesAnswer { absences }).into_response())
}

#[derive(Serialize)]
struct AbsencesAnswer<'a> {
    absences: Vec<AbsenceInFull<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AbsenceInFull<'a> {
    #[serde(flatten)]
    absence: Absence<'a>,
    staff_member: Option<StaffMember<'a>>,
    superior: Option<StaffMember<'a>>,
}

/// Gives a member of the staff the name to show.
fn under_shown_name(member: &mut staff_member::Model) {
    member.display_name = Some(shown_name(member).to_string());
}

/// The name a member of the staff chose, else their tag, their username, then their
/// identifier.
fn shown_name(member: &staff_member::Model) -> &str {
    let chosen = [&member.display_name, &member.user_tag, &member.username];
    chosen
        .into_iter()
        .filter_map(Option::as_deref)
        .chain([member.user_id.as_str()])
        .find(|name| !name.is_empty())
        .unwrap_or(&member.id)
}
