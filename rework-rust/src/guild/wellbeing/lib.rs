//! `/api/dashboard/guilds/{guild_id}/wellbeing`: the confidential cell that
//! follows the members in difficulty. Administering the dashboard opens
//! nothing here: only the owner says who is in the cell, and who directs it.
//!
//! Each opening of a case or of a person's file is written down, and the cell is
//! warned on Discord of what its owner chose.
mod alerts;
pub mod cases;
pub mod formulaires;
pub mod oversight;
pub mod people;
mod routes;
pub mod setup;
pub mod status;

pub use routes::routes;
use runique::prelude::serde_json::json;
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_cache::{shared_with_bot::forget_server_at_once, wellbeing_team};
use base_database::db::now;
use base_discord::server_content::server;
use base_security::secret_box;
use base_web::response::Failure;
use entities_support::{
    wellbeing_break_glass_log as emergency, wellbeing_case as case, wellbeing_config as config,
};
use guild_core::{access::InGuild, features::sections::Sections, journal};

const MODULE: &str = "wellbeing";
const JOURNAL: &str = "Suivi confidentiel";

/// Past this many hours, a session no longer opens what the cases hold.
const LONGEST_SESSION: i64 = 12;

const CLOSED: &str = "CLOSED";

/// The cell of a server, as the member who asks sees it.
pub struct Cell {
    member: InGuild,
    config: Option<config::Model>,
    is_in_team: bool,
    /// The owner, or someone they named: may ask for an emergency access.
    is_director: bool,
    /// Who is in the cell decides who reads the cases: the owner's alone.
    is_owner: bool,
    /// The emergency access under way, when they aren't in the team.
    emergency: Option<emergency::Model>,
}

impl Cell {
    /// Refuses a server where the module is off. The roles are those
    /// of a few seconds ago at the most: one taken back opens nothing more.
    ///
    /// On the heap: every route of the cell waits for it.
    async fn enter(db: &ADb, member: InGuild) -> Result<Self, Failure> {
        Box::pin(Self::read(db, member)).await
    }

    async fn read(db: &ADb, member: InGuild) -> Result<Self, Failure> {
        let (id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
        let roles = async {
            let found = tokio::try_join!(server::server(id), wellbeing_team::opening(id, user_id))?;
            Ok::<_, Failure>(found)
        };
        let config = async {
            let config = search!(config::Entity => GuildId eq id).first(db).await?;
            Ok::<_, Failure>(config)
        };
        let (_, config, (server, me)) =
            tokio::try_join!(Sections::of(db, &member, MODULE), config, roles)?;

        let is_owner = (*server)
            .as_ref()
            .is_some_and(|server| server.belongs_to(user_id));
        let me = (*me).as_ref();
        let is_listed = |users: &Option<Vec<String>>, roles: &Option<Vec<String>>| {
            listed(users).iter().any(|id| id == user_id)
                || me.is_some_and(|me| listed(roles).iter().any(|role| me.has_role(role)))
        };
        let is_in_team = config.as_ref().is_some_and(|config| {
            config.enabled && is_listed(&config.team_user_ids, &config.team_role_ids)
        });
        let is_director = is_owner
            || config.as_ref().is_some_and(|config| {
                is_listed(&config.director_user_ids, &config.director_role_ids)
            });
        // Only one approved and still running counts.
        let emergency = if is_director && !is_in_team {
            search!(emergency::Entity =>
                GuildId eq id,
                ActorId eq user_id,
                Status eq "APPROVED",
                ExpiresAt gt now(),
                desc ExpiresAt)
            .first(db)
            .await?
        } else {
            None
        };
        Ok(Self {
            member,
            config,
            is_in_team,
            is_director,
            is_owner,
            emergency,
        })
    }

    /// The same, for the team alone.
    async fn enter_as_team(db: &ADb, member: InGuild) -> Result<Self, Failure> {
        let cell = Self::enter(db, member).await?;
        if cell.is_in_team {
            Ok(cell)
        } else {
            Err(closed("api.wellbeing_cell_only"))
        }
    }

    /// The same, for the team and its directors: figures and accesses, never
    /// what a case holds.
    async fn enter_as_team_or_director(db: &ADb, member: InGuild) -> Result<Self, Failure> {
        let cell = Self::enter(db, member).await?;
        if cell.is_in_team || cell.is_director {
            Ok(cell)
        } else {
            Err(closed("api.wellbeing_denied"))
        }
    }

    /// The same, for who may read the cases: the team, or a director under an emergency
    /// access. An old session opens none.
    async fn enter_to_read(db: &ADb, member: InGuild) -> Result<Self, Failure> {
        let cell = Self::enter(db, member).await?;
        if !cell.reads_cases() {
            return Err(closed("api.wellbeing_cases_closed"));
        }
        check_session(&cell.member)?;
        Ok(cell)
    }

    /// Whether `user_id` is in the team too: only they follow a case.
    async fn has_in_team(&self, user_id: &str) -> Result<bool, Failure> {
        let Some(config) = self.config.as_ref().filter(|config| config.enabled) else {
            return Ok(false);
        };
        if listed(&config.team_user_ids).iter().any(|id| id == user_id) {
            return Ok(true);
        }
        let roles = listed(&config.team_role_ids);
        let known = server::member(self.guild_id(), user_id).await?;
        Ok((*known)
            .as_ref()
            .is_some_and(|known| roles.iter().any(|role| known.has_role(role))))
    }

    /// Writes in the journal what was just done, and has the bot read the
    /// server again. `kind` is `Manuel` or `Sécurité`.
    async fn noted(&self, engine: &AEngine, kind: &str, action: &str, details: &str) {
        let entry = journal::Entry {
            module: JOURNAL,
            action,
            details,
            kind,
            channel_id: None,
        };
        journal::note(&engine.db, &self.member, entry).await;
        forget_server_at_once(engine, self.guild_id()).await;
    }

    fn is_enabled(&self) -> bool {
        self.config.as_ref().is_some_and(|config| config.enabled)
    }

    /// Whether they may read the cases.
    fn reads_cases(&self) -> bool {
        self.is_enabled() && (self.is_in_team || (self.is_director && self.emergency.is_some()))
    }

    fn guild_id(&self) -> &str {
        &self.member.guild_id
    }

    fn user_id(&self) -> &str {
        &self.member.session.user_id
    }

    fn user_name(&self) -> &str {
        &self.member.session.username
    }

    /// The cases of the server they may know of: neither those in the bin, nor
    /// one about them.
    fn visible_cases(&self) -> Condition {
        self.cases_in(Place::Desk)
    }

    /// The same for those at `place`.
    fn cases_in(&self, place: Place) -> Condition {
        let deleted_at = case::Column::DeletedAt;
        Condition::all()
            .add(case::Column::GuildId.eq(self.guild_id()))
            .add(match place {
                Place::Desk => deleted_at.is_null(),
                Place::Bin => deleted_at.is_not_null(),
            })
            .add(
                Condition::any()
                    .add(case::Column::SubjectUserId.is_null())
                    .add(case::Column::SubjectUserId.ne(self.user_id())),
            )
    }

    /// What an emergency access opens: every case, one alone, or those of a member.
    fn opened_by_emergency(&self) -> Condition {
        let all = Condition::all();
        let Some(access) = self.emergency.as_ref().filter(|_| !self.is_in_team) else {
            return all;
        };
        let named = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
        if let Some(case_id) = named(&access.case_id) {
            all.add(case::Column::Id.eq(case_id))
        } else if let Some(subject) = named(&access.subject_user_id) {
            all.add(case::Column::SubjectUserId.eq(subject))
        } else {
            all
        }
    }
}

/// Where a case is.
#[derive(Clone, Copy)]
enum Place {
    Desk,
    /// Thrown away: the cell still puts it back.
    Bin,
}

/// Refuses an old session: a computer left signed in for days doesn't open the
/// cell. The dashboard knows the code, and offers to sign in again.
fn check_session(member: &InGuild) -> Result<(), Failure> {
    if !member.session.is_older_than(LONGEST_SESSION) {
        return Ok(());
    }
    let why = json!({
        "error": t("api.wellbeing_sign_in_again"),
        "code": "WELLBEING_REAUTH",
    });
    Err(Failure::Refused(StatusCode::FORBIDDEN, why))
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Seals a text of the cell; without a key, nothing is written in clear.
fn sealed(text: &str, context: &str) -> Result<String, Failure> {
    secret_box::seal_wellbeing(text, context).ok_or_else(|| {
        refused(
            StatusCode::SERVICE_UNAVAILABLE,
            "api.encryption_unavailable",
        )
    })
}

/// A sealed text as the cell reads it; sealed with another key, or moved from another
/// server, it can't be.
fn readable_text(text: &str, context: &str) -> String {
    secret_box::open_wellbeing(text, context)
        .unwrap_or_else(|| t("api.wellbeing_unreadable").into_owned())
}

fn closed(why: &str) -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, &t(why))
}

/// A list of identifiers the database may leave empty.
fn listed(ids: &Option<Vec<String>>) -> &[String] {
    ids.as_deref().unwrap_or_default()
}
