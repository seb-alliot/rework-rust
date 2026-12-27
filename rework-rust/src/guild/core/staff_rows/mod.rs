//! The rows of the staff and of its planning as the dashboard reads them: every column,
//! under the name the database gives it. Each comes as a struct, to write as such or
//! flattened in a larger one, and as a value.
mod planning;
mod sections;
mod staff;

pub use planning::{
    Call, Invitee, Meeting, Presence, Task, call, invitee, meeting, presence, task,
};
pub use sections::{
    LevelRule, NotificationTarget, RoleRule, SectionSettings, level_rule, notification_target,
    role_rule, settings,
};
pub use staff::{Absence, StaffMember, VoiceSession, absence, staff_member, voice_session};

use runique::{prelude::*, utils::aliases::ADb};

use entities_team::staff_member as member_row;

/// The members of the staff `ids` name, by their identifier.
pub async fn staff_by_id<'a>(
    db: &ADb,
    ids: impl Iterator<Item = &'a str>,
) -> Result<HashMap<String, member_row::Model>, DbErr> {
    let ids: HashSet<&str> = ids.collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let members = member_row::Entity::find()
        .filter(member_row::Column::Id.is_in(ids))
        .all(db)
        .await?;
    Ok(members
        .into_iter()
        .map(|member| (member.id.clone(), member))
        .collect())
}
