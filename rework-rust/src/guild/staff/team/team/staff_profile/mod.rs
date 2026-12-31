//! `GET /api/dashboard/users/{user_id}/profile` and `…/staff-stats`, with
//! `?guildId=`: the career of a member of the staff on a server, and their figures.
//!
//! Everyone reads their own, but for the notes of the managers. A colleague's shows
//! each block to who may see its section.
mod figures;
mod public_profile;
mod rows;
mod shown;

use runique::prelude::*;

use crate::{DIRECTORY, section_closed};
use base_auth::signed_in::SignedIn;
use base_discord::server_content::server;
use base_web::{request::non_empty, response::Failure};
use guild_core::{
    access::InGuild, features::sections::Sections, user::public_profile::roles::roles_of,
};

pub use figures::{read_stats, totals};
pub use rows::Rows;

#[derive(Deserialize)]
pub struct PersonInPath {
    pub user_id: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnServer {
    #[serde(default, deserialize_with = "non_empty")]
    guild_id: Option<String>,
}

impl OnServer {
    /// The reader on the server asked about; refused when it is closed to them.
    async fn reader(self, engine: &AEngine, SignedIn(who): SignedIn) -> Result<InGuild, Failure> {
        let missing = || Failure::wrong("api.guild_id_invalid");
        let guild_id = self.guild_id.ok_or_else(missing)?;
        InGuild::reading(engine, who, &guild_id).await
    }
}

/// What the reader sees of the file.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visibility {
    discipline: bool,
    absences: bool,
    tutoring: bool,
    manager_notes: bool,
    api_keys: bool,
}

impl Visibility {
    pub const WHOLE: Self = Self {
        discipline: true,
        absences: true,
        tutoring: true,
        manager_notes: true,
        api_keys: true,
    };

    /// Refuses who may not see the staff.
    async fn of(db: &ADb, reader: &InGuild, user_id: &str) -> Result<Self, Failure> {
        let is_own = user_id == reader.session.user_id;
        let is_admin = reader.access.can_manage_settings();
        let sections = if is_own || is_admin {
            None
        } else {
            Some(Sections::of_any_module(db, reader).await?)
        };
        let sees = |key: &str| sections.as_ref().is_none_or(|open| !open.hides(key));
        if !sees(DIRECTORY) {
            return Err(section_closed());
        }
        Ok(Self {
            discipline: sees("discipline"),
            absences: sees("absences"),
            tutoring: sees("tutoring"),
            // Written for those in charge, not for the person.
            manager_notes: is_admin,
            api_keys: is_own && is_admin,
        })
    }
}

/// `GET /api/dashboard/users/{user_id}/profile?guildId=`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    signed_in: SignedIn,
    Path(PersonInPath { user_id }): Path<PersonInPath>,
    Query(asked): Query<OnServer>,
) -> Result<Response, Failure> {
    let reader = asked.reader(&engine, signed_in).await?;
    read_as(&engine, &reader, &user_id).await
}

/// The same for `reader`, already let in on the server.
pub async fn read_as(
    engine: &AEngine,
    reader: &InGuild,
    user_id: &str,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let visibility = Visibility::of(db, reader, user_id).await?;
    let rows = Rows::of(db, &reader.guild_id, user_id, visibility).await?;
    let rows = rows.ok_or_else(|| Failure::unknown("api.staff_member_not_found"))?;
    let roles = match &rows.public_profile {
        Some(profile) => {
            let snapshot = profile.roles_snapshot.as_deref().unwrap_or_default();
            // The file is worth showing without them.
            match server::server(&profile.guild_id).await {
                Ok(server) => (*server)
                    .as_ref()
                    .map(|server| roles_of(server, snapshot))
                    .unwrap_or_default(),
                Err(error) => {
                    tracing::warn!(%error, "profil staff sans ses rôles");
                    Vec::new()
                }
            }
        }
        None => Vec::new(),
    };
    Ok(Json(rows.shown(&roles, visibility)).into_response())
}
