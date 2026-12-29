//! `GET /wellbeing/cases`: the cases of the server without what they hold, which is read
//! one case at a time. `?subjectUserId=` leaves those of a member alone, `?trash=1` shows
//! the bin to the cell.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{Cell, Place, alerts, people::team, readable_text};
use base_web::response::Failure;
use base_writing::format::{IsoDate, is_discord_id};
use entities_support::wellbeing_case as case;
use guild_core::access::InGuild;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wanted {
    subject_user_id: Option<String>,
    trash: Option<String>,
}

impl Wanted {
    /// The cell alone puts a case back: it alone sees the bin.
    pub(super) fn is_for_bin(&self, cell: &Cell) -> bool {
        self.trash.as_deref() == Some("1") && cell.is_in_team
    }
}

/// What the list shows of a case.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "case::Entity")]
struct Header {
    id: String,
    guild_id: String,
    subject_user_id: Option<String>,
    subject_name: String,
    title: String,
    category: String,
    severity: String,
    status: String,
    source: String,
    assignee_id: Option<String>,
    stage: Option<String>,
    tag_ids: Option<Vec<String>>,
    review_at: Option<NaiveDateTime>,
    last_activity_at: NaiveDateTime,
    created_at: NaiveDateTime,
    updated_at: NaiveDateTime,
    deleted_at: Option<NaiveDateTime>,
    deleted_by_name: Option<String>,
    purge_requested_by_id: Option<String>,
    purge_requested_by_name: Option<String>,
    purge_requested_at: Option<NaiveDateTime>,
}

#[derive(Serialize)]
struct CasesAnswer {
    cases: Vec<ListedCase>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedCase {
    id: String,
    guild_id: String,
    subject_user_id: Option<String>,
    subject_name: String,
    title: String,
    category: String,
    severity: String,
    status: String,
    source: String,
    assignee_id: Option<String>,
    stage: Option<String>,
    tag_ids: Vec<String>,
    review_at: Option<IsoDate>,
    last_activity_at: IsoDate,
    created_at: IsoDate,
    updated_at: IsoDate,
    deleted_at: Option<IsoDate>,
    deleted_by_name: Option<String>,
    purge_requested_by_id: Option<String>,
    purge_requested_by_name: Option<String>,
    purge_requested_at: Option<IsoDate>,
    /// About someone of the cell: hidden from them, the others are told.
    subject_is_team_member: bool,
}

impl ListedCase {
    fn of(case: Header, team: &HashSet<String>) -> Self {
        let subject = case.subject_user_id.as_ref();
        Self {
            subject_is_team_member: subject.is_some_and(|id| team.contains(id)),
            subject_name: readable_text(&case.subject_name, &case.guild_id),
            title: readable_text(&case.title, &case.guild_id),
            id: case.id,
            guild_id: case.guild_id,
            subject_user_id: case.subject_user_id,
            category: case.category,
            severity: case.severity,
            status: case.status,
            source: case.source,
            assignee_id: case.assignee_id,
            stage: case.stage,
            tag_ids: case.tag_ids.unwrap_or_default(),
            review_at: case.review_at.map(IsoDate),
            last_activity_at: IsoDate(case.last_activity_at),
            created_at: IsoDate(case.created_at),
            updated_at: IsoDate(case.updated_at),
            deleted_at: case.deleted_at.map(IsoDate),
            deleted_by_name: case.deleted_by_name,
            purge_requested_by_id: case.purge_requested_by_id,
            purge_requested_by_name: case.purge_requested_by_name,
            purge_requested_at: case.purge_requested_at.map(IsoDate),
        }
    }
}

fn answer(cases: Vec<ListedCase>) -> Response {
    Json(CasesAnswer { cases }).into_response()
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(wanted): Query<Wanted>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_to_read(db, member).await?;
    let is_for_bin = wanted.is_for_bin(&cell);
    let subject = wanted.subject_user_id.filter(|id| is_discord_id(id));
    // An emergency access to one member shows nothing of another.
    if let (false, Some(access), Some(asked)) = (cell.is_in_team, &cell.emergency, &subject)
        && access.case_id.as_deref().is_none_or(str::is_empty)
        && let Some(opened) = access.subject_user_id.as_deref()
        && !opened.is_empty()
        && opened != asked
    {
        return Ok(answer(Vec::new()));
    }
    let place = if is_for_bin { Place::Bin } else { Place::Desk };
    let cases = headers(db, &cell, place, subject.as_deref()).await?;
    let team = if cases.iter().any(|case| case.subject_user_id.is_some()) {
        team::ids(&cell).await
    } else {
        HashSet::new()
    };

    let count = cases.len();
    let event = if cell.is_in_team {
        alerts::TEAM_READ
    } else {
        // Each reading leaves a trace, without what the cases hold.
        let about = subject.map_or_else(String::new, |id| format!(" pour le membre {id}"));
        let details = format!("Accès d'urgence : {count} dossier(s) consulté(s){about}.");
        let action = "Consultation Cellule de suivi";
        cell.noted(&engine, "Sécurité", action, &details).await;
        alerts::EMERGENCY_READ
    };
    let name = if cell.is_in_team {
        "alert_team_read"
    } else {
        "alert_emergency_read"
    };
    let (actor, count) = (alerts::mention(cell.user_id()), count.to_string());
    let text = alerts::text_of(name, &[("actor", &actor), ("count", &count)]);
    cell.tell(db, event, text, Vec::new());

    let cases = cases.into_iter().map(|case| ListedCase::of(case, &team));
    Ok(answer(cases.collect()))
}

async fn headers(
    db: &ADb,
    cell: &Cell,
    place: Place,
    subject: Option<&str>,
) -> Result<Vec<Header>, DbErr> {
    let mut cases = case::Entity::find()
        .filter(cell.cases_in(place))
        .filter(cell.opened_by_emergency());
    if let Some(subject) = subject {
        cases = cases.filter(case::Column::SubjectUserId.eq(subject));
    }
    cases
        .order_by_desc(case::Column::UpdatedAt)
        .into_partial_model::<Header>()
        .all(db)
        .await
}
