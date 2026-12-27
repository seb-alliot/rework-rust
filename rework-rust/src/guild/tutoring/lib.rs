//! `/api/dashboard/guilds/{guild_id}/tutoring`: bringing a newcomer of the
//! staff up to their grade, with a tutor and objectives to reach.
//!
//! Here are the settings and the objectives of the server. The tutorings
//! themselves grant Discord roles and write to boards: the bot keeps them.
pub mod candidates;
pub mod formulaires;
pub mod objectives;
pub mod ongoing_in_full;
pub mod overview;
mod routes;
pub mod settings;
pub mod trial_periods;
pub mod tutoring_changes;
pub mod tutoring_sheet;

pub use routes::routes;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_web::response::Failure;
use entities_team::staff_member;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

/// The module, and its section.
const TUTORING: &str = "tutoring";
const JOURNAL: &str = "Tutoring";

enum Doing {
    Reading,
    /// Reading one's own tutoring: a newcomer follows theirs even when the
    /// section is hidden from their role.
    ReadingOwn,
    /// For those in charge of tutoring: administrators and the staff's tutors.
    Managing,
}

/// Refuses a server where tutoring is off, a reader whose role hides the
/// section and a change by someone not in charge. Gives the server whose
/// data this one uses.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<String, Failure> {
    let rights = Sections::of(db, member, TUTORING).await?.rights(TUTORING);
    let is_admin = member.access.can_manage_settings();
    let data_id = data_server(db, &member.guild_id).await;
    match doing {
        Doing::ReadingOwn => return Ok(data_id),
        Doing::Reading if is_admin || rights.can_view => return Ok(data_id),
        Doing::Reading => return Err(sections::closed(TUTORING)),
        Doing::Managing if is_admin => return Ok(data_id),
        Doing::Managing => {}
    }
    let line = staff_line(db, &data_id, &member.session.user_id).await?;
    if line.is_some_and(|(_, is_tutor)| is_tutor) {
        Ok(data_id)
    } else {
        let why = t("api.tutoring_managers_only");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// Whether the member is in charge of tutoring: an administrator, or one of
/// the staff's tutors.
fn is_in_charge(member: &InGuild, is_tutor: bool) -> bool {
    member.access.can_manage_settings() || is_tutor
}

/// The line of `user_id` in the staff of the server and whether they tutor,
/// the oldest line where an old database kept two.
async fn staff_line(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<(String, bool)>, DbErr> {
    staff_member::Entity::find()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::IsTutor])
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(staff_member::Column::UserId.eq(user_id))
        .order_by_asc(staff_member::Column::CreatedAt)
        .into_tuple::<(String, bool)>()
        .one(db)
        .await
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(db, member, JOURNAL, action, details).await;
}

/// The `rows` of each owner, in the order they come.
pub fn by_owner<'a, T>(
    rows: &'a [T],
    owner: impl Fn(&'a T) -> &'a str,
) -> HashMap<&'a str, Vec<&'a T>> {
    let mut owned: HashMap<&str, Vec<&T>> = HashMap::new();
    for row in rows {
        owned.entry(owner(row)).or_default().push(row);
    }
    owned
}
