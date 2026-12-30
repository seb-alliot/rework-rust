//! `GET /tutoring/periods/{period_id}`: the sheet of one tutoring, for those
//! it concerns. Also who the member is on a tutoring, which every route under
//! that path asks first.
mod sheet_content;

use runique::{prelude::*, translation::t};

use super::{Doing, enter, is_in_charge, staff_line};
use base_web::response::Failure;
use entities_team::{staff_member, testing_period as period};
use guild_core::access::InGuild;
use sheet_content::{Sheet, SheetRows};

#[derive(Deserialize)]
pub struct TutoringInPath {
    pub(super) period_id: String,
}

/// The place of a member on a tutoring.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// In charge of tutoring on the server: every tutoring is theirs.
    Manager,
    Mentor,
    Apprentice,
}

impl Role {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Manager => "manager",
            Self::Mentor => "mentor",
            Self::Apprentice => "apprentice",
        }
    }

    /// Whether the member follows the newcomer: objectives, reports, missions.
    pub(super) fn coaches(self) -> bool {
        self != Self::Apprentice
    }
}

/// A tutoring the member may open.
pub(super) struct Entered {
    /// The server whose data this one uses, but for the staff.
    pub data_id: String,
    pub tutoring: period::Model,
    pub role: Role,
    /// How the journal names the newcomer.
    pub newcomer_name: String,
}

/// A tutoring stays with its own server, even inside a network.
async fn of_server(
    db: &ADb,
    guild_id: &str,
    period_id: &str,
) -> Result<Option<period::Model>, DbErr> {
    search!(period::Entity => Id eq period_id, GuildId eq guild_id)
        .first(db)
        .await
}

/// Refuses a server where tutoring is off, a tutoring of another server and
/// a member the tutoring doesn't concern.
pub(super) async fn enter_tutoring(
    db: &ADb,
    member: &InGuild,
    period_id: &str,
) -> Result<Entered, Failure> {
    let data_id = enter(db, member, Doing::ReadingOwn).await?;
    let (line, tutoring) = tokio::try_join!(
        staff_line(db, &member.guild_id, &member.session.user_id),
        of_server(db, &member.guild_id, period_id),
    )?;
    let Some(tutoring) = tutoring else {
        let why = t("api.tutoring_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let is_tutor = line.as_ref().is_some_and(|(_, is_tutor)| *is_tutor);
    let staff_id = line.as_ref().map(|(staff_id, _)| staff_id.as_str());
    let role = if is_in_charge(member, is_tutor) {
        Some(Role::Manager)
    } else if staff_id.is_some() && tutoring.mentor_id.as_deref() == staff_id {
        Some(Role::Mentor)
    } else if staff_id == Some(tutoring.staff_user_id.as_str()) {
        Some(Role::Apprentice)
    } else {
        None
    };
    let Some(role) = role else {
        let why = t("api.tutoring_not_yours");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    };

    let newcomer_name = staff_name(db, &tutoring.staff_user_id).await?;
    Ok(Entered {
        data_id,
        tutoring,
        role,
        newcomer_name,
    })
}

/// How the journal names the member of the staff `line`.
pub(super) async fn staff_name(db: &ADb, line: &str) -> Result<String, DbErr> {
    let newcomer = staff_member::Entity::find_by_id(line)
        .select_only()
        .columns([
            staff_member::Column::DisplayName,
            staff_member::Column::Username,
            staff_member::Column::UserId,
        ])
        .into_tuple::<(Option<String>, Option<String>, String)>()
        .one(db)
        .await?;
    Ok(newcomer.map_or_else(
        || line.to_string(),
        |(display_name, username, user_id)| {
            [display_name, username]
                .into_iter()
                .flatten()
                .find(|name| !name.is_empty())
                .unwrap_or(user_id)
        },
    ))
}

/// `GET /tutoring/periods/{period_id}`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter_tutoring(db, &member, &period_id).await?;
    let rows = SheetRows::of(db, &entered.data_id, &entered.tutoring).await?;
    Ok(in_answer(Some(rows.shown(&entered.tutoring)), entered.role))
}

/// What the changes of a tutoring answer: its sheet read again, `null` once it
/// is gone, and the place of the member on it.
pub(super) async fn answer(db: &ADb, entered: &Entered) -> Result<Response, DbErr> {
    let tutoring = &entered.tutoring;
    let Some(tutoring) = of_server(db, &tutoring.guild_id, &tutoring.id).await? else {
        return Ok(in_answer(None, entered.role));
    };
    let rows = SheetRows::of(db, &entered.data_id, &tutoring).await?;
    Ok(in_answer(Some(rows.shown(&tutoring)), entered.role))
}

#[derive(Serialize)]
struct SheetAnswer<'a> {
    period: Option<Sheet<'a>>,
    role: &'static str,
}

fn in_answer(period: Option<Sheet<'_>>, role: Role) -> Response {
    let role = role.name();
    Json(SheetAnswer { period, role }).into_response()
}
