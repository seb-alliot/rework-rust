//! `/api/dashboard/guilds/{guild_id}/absences`: the absences the staff
//! declared, what the planning shows around them, each member's calendar
//! link and the settings of the section.
//!
//! Declaring and deciding an absence stay with the bot: it tells Discord about
//! each of them.
mod calendar;
mod deletion;
mod export;
mod extras;
mod ical_link;
pub(in crate::guild) mod rows;
mod settings;
mod superiors;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

pub use self::{
    calendar::read as read_calendar,
    deletion::remove,
    export::read as read_export,
    extras::read as read_extras,
    ical_link::{read as read_ical_link, renew as renew_ical_link},
    settings::{read as read_settings, write as write_settings, write_approval},
    superiors::read as read_superiors,
};
use super::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::response::Failure,
    entities::{staff_absence as absence, staff_member},
    routes::bot_rust::live_updates,
};

/// The module the absences belong to, and its section.
const ABSENCES: &str = "absences";

#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
}

/// Refuses a server where the module is off, and what the member may not do
/// in its section.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, ABSENCES).await?.rights(ABSENCES);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if !rights.can_view => Err(sections::closed(ABSENCES)),
        Doing::Writing if !rights.can_configure => Err(sections::admins_only()),
        _ => Ok(()),
    }
}

/// Writes in the journal what was just done to the absences.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Staff Management",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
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
    let absences = absence::Entity::find()
        .filter(absence::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(absence::Column::StartDate)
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
        staff_member::Entity::find()
            .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
            .filter(staff_member::Column::UserId.is_in(superior_ids.iter().copied()))
            .all(db)
            .await
    };
    let (away, superiors) = tokio::try_join!(away, superiors)?;

    let absences: Vec<Value> = absences
        .iter()
        .map(|absence| {
            let superior = absence.superior_user_id.as_deref().and_then(|superior| {
                let member = superiors.iter().find(|member| member.user_id == superior)?;
                Some(named(member, superior))
            });
            let mut shown = rows::absence(absence);
            shown["staffMember"] = away
                .get(absence.staff_user_id.as_str())
                .map(|member| named(member, &absence.staff_user_id))
                .into();
            shown["superior"] = superior.into();
            shown
        })
        .collect();
    Ok(Json(json!({ "absences": absences })).into_response())
}

/// A member of the staff under the name to show: the one they chose, their
/// tag, their username, then their identifier.
fn named(member: &staff_member::Model, fallback: &str) -> Value {
    let name = [&member.display_name, &member.user_tag, &member.username]
        .into_iter()
        .filter_map(|name| name.as_deref())
        .chain([member.user_id.as_str(), fallback])
        .find(|name| !name.is_empty());
    let mut shown = rows::staff_member(member);
    shown["displayName"] = name.into();
    shown
}

/// The members of the staff `ids` name, by their identifier.
pub(in crate::guild) async fn staff_by_id<'a>(
    db: &ADb,
    ids: impl Iterator<Item = &'a str>,
) -> Result<HashMap<String, staff_member::Model>, DbErr> {
    let ids: HashSet<&str> = ids.collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let members = staff_member::Entity::find()
        .filter(staff_member::Column::Id.is_in(ids))
        .all(db)
        .await?;
    Ok(members
        .into_iter()
        .map(|member| (member.id.clone(), member))
        .collect())
}
