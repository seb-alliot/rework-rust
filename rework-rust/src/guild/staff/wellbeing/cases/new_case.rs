//! `POST /wellbeing/cases`: a case opened by the cell, from its page or from a message
//! that worried it. `POST /wellbeing/cases/from-ticket`: a ticket that becomes one.
use runique::{
    prelude::{serde_json::json, *},
    sea_orm::{DatabaseTransaction, SqlErr, TransactionTrait},
};

use super::case_record::{Done, add_events};
use crate::{
    Cell,
    cases::{
        follow_up::{
            case_changes::{SEVERITIES, known_tags, one_of, review_day},
            case_plans::add_plan,
            crisis,
        },
        reading::whole_case::case_answer,
    },
    sealed,
    setup::words_of_new_case::category_and_plan,
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{is_discord_id, iso_date},
    sent_values::{cut_text, text},
};
use entities_support::{
    ticket::{self, TicketStatus},
    wellbeing_case as case, wellbeing_distress_signal as signal,
};
use guild_core::{access::Own, network::data_server_of};
use guild_tickets::cycle::{Actor, ending::closing};

const LONGEST_TITLE: usize = 160;
const LONGEST_SUMMARY: usize = 4000;
const USUAL_SEVERITY: &str = "NORMAL";

/// A case to open, wherever it comes from.
struct NewCase<'a> {
    subject_user_id: Option<&'a str>,
    subject_name: &'a str,
    title: &'a str,
    summary: &'a str,
    category: &'a str,
    severity: &'a str,
    assignee_id: Option<&'a str>,
    review_at: Option<NaiveDateTime>,
    /// `None` for the page of the cell.
    source: Option<&'static str>,
    ticket_id: Option<&'a str>,
    tag_ids: Vec<String>,
}

impl NewCase<'_> {
    /// Refuses what the cell can't open. Discord is asked about who follows it.
    async fn check(&self, cell: &Cell) -> Result<(), Failure> {
        let bad_request = |why| Err(Failure::wrong(why));
        if self.subject_name.is_empty() || self.title.is_empty() || self.summary.is_empty() {
            return bad_request("api.wellbeing_case_fields_required");
        }
        // Hidden from its subject at once: they would open it and never see it again.
        if self.subject_user_id == Some(cell.user_id()) {
            return bad_request("api.wellbeing_case_about_you");
        }
        let Some(assignee_id) = self.assignee_id else {
            return Ok(());
        };
        if !is_discord_id(assignee_id) || !cell.has_in_team(assignee_id).await? {
            return bad_request("api.wellbeing_assignee_not_in_cell");
        }
        if self.subject_user_id == Some(assignee_id) {
            return bad_request("api.wellbeing_task_assignee_is_subject");
        }
        Ok(())
    }

    /// Writes the case, already checked, its history and the tasks it comes with. Gives
    /// its identifier.
    async fn write(
        self,
        transaction: &DatabaseTransaction,
        cell: &Cell,
    ) -> Result<String, Failure> {
        let (category, plan) = category_and_plan(cell.config.as_ref(), self.category);
        let mut opened = case::ActiveModel {
            guild_id: Set(cell.guild_id().to_owned()),
            subject_user_id: Set(self.subject_user_id.map(str::to_owned)),
            subject_name: Set(sealed(self.subject_name, cell.guild_id())?),
            title: Set(sealed(self.title, cell.guild_id())?),
            summary: Set(sealed(self.summary, cell.guild_id())?),
            category: Set(category),
            severity: Set(self.severity.to_owned()),
            created_by_id: Set(cell.user_id().to_owned()),
            created_by_name: Set(cell.user_name().to_owned()),
            assignee_id: Set(self.assignee_id.map(str::to_owned)),
            review_at: Set(self.review_at),
            ticket_id: Set(self.ticket_id.map(str::to_owned)),
            tag_ids: Set(Some(self.tag_ids)),
            ..Default::default()
        };
        if let Some(source) = self.source {
            opened.source = Set(source.to_owned());
        }
        let case = opened.insert(transaction).await.map_err(as_moved_ticket)?;

        let review_day = self.review_at.as_ref().map(iso_date);
        let mut done: Vec<Done<'_>> = vec![("CREATED", self.source)];
        if self.assignee_id.is_some() {
            done.push(("ASSIGNEE", self.assignee_id));
        }
        if review_day.is_some() {
            done.push(("REVIEW", review_day.as_deref()));
        }
        add_events(transaction, cell, &case.id, &done).await?;
        if !plan.is_empty() {
            add_plan(transaction, cell, &case.id, &plan).await?;
        }
        crisis::apply_if_due(transaction, cell, &case, None).await?;
        Ok(case.id)
    }
}

/// A ticket becomes one case only: the second of two transfers is refused.
fn as_moved_ticket(error: DbErr) -> Failure {
    match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => already_moved(),
        _ => error.into(),
    }
}

fn already_moved() -> Failure {
    Failure::because(StatusCode::CONFLICT, "api.wellbeing_ticket_already_moved")
}

fn tell_opened(db: &ADb, cell: &Cell, assignee_id: Option<&str>) {
    let also_told = assignee_id.map(str::to_owned).into_iter().collect();
    cell.tell_case_change(db, "créé", also_told);
}

/// `POST /wellbeing/cases`: `{ subjectUserId?, subjectName, title, category, severity,
/// summary, assigneeId?, reviewAt?, signalId?, tagIds? }`. The signal it comes from is
/// then settled.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let no_signal = || Failure::unknown("api.wellbeing_signal_not_found");

    let signal_id = cut_text(text(sent.get("signalId")), 64);
    if !signal_id.is_empty() {
        let waiting = search!(signal::Entity =>
            Id eq signal_id, GuildId eq cell.guild_id(), HandledAt isnull)
        .count(db)
        .await?;
        if waiting == 0 {
            return Err(no_signal());
        }
    }
    let assignee_id = cut_text(text(sent.get("assigneeId")), 20);
    let new = NewCase {
        subject_user_id: Some(cut_text(text(sent.get("subjectUserId")), 20))
            .filter(|id| is_discord_id(id)),
        subject_name: cut_text(text(sent.get("subjectName")), 80),
        title: cut_text(text(sent.get("title")), LONGEST_TITLE),
        summary: cut_text(text(sent.get("summary")), LONGEST_SUMMARY),
        category: text(sent.get("category")),
        severity: one_of(&SEVERITIES, sent.get("severity")).unwrap_or(USUAL_SEVERITY),
        assignee_id: Some(assignee_id).filter(|id| !id.is_empty()),
        review_at: review_day(sent.get("reviewAt")).flatten(),
        source: (!signal_id.is_empty()).then_some("DISTRESS"),
        ticket_id: None,
        tag_ids: known_tags(&cell, sent.get("tagIds")),
    };
    new.check(&cell).await?;

    let transaction = db.begin().await?;
    let case_id = new.write(&transaction, &cell).await?;
    if !signal_id.is_empty() {
        let settled = signal::ActiveModel {
            handled_at: Set(Some(now())),
            handled_by_id: Set(Some(cell.user_id().to_owned())),
            handled_by_name: Set(Some(cell.user_name().to_owned())),
            outcome: Set(Some("CASE".to_owned())),
            case_id: Set(Some(case_id.clone())),
            ..Default::default()
        };
        let settled = signal::Entity::update_many()
            .set(settled)
            .filter(signal::Column::Id.eq(signal_id))
            .filter(signal::Column::GuildId.eq(cell.guild_id()))
            .filter(signal::Column::HandledAt.is_null())
            .exec(&transaction)
            .await?;
        // Settled by someone else in the meantime: this case isn't kept.
        if settled.rows_affected == 0 {
            return Err(no_signal());
        }
    }
    transaction.commit().await?;

    tell_opened(db, &cell, Some(assignee_id).filter(|id| !id.is_empty()));
    case_answer(db, &case_id, StatusCode::CREATED, None).await
}

/// `POST /wellbeing/cases/from-ticket`: `{ ticketId, closeTicket? }`.
pub async fn from_ticket(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let ticket_id = cut_text(text(sent.get("ticketId")), 64);
    let data_id = data_server_of(db, cell.guild_id(), ticket::Entity).await;
    let ticket = search!(ticket::Entity => Id eq ticket_id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(|| Failure::unknown("api.wellbeing_ticket_not_found"))?;
    let moved = search!(case::Entity => TicketId eq ticket.id.as_str())
        .count(db)
        .await?;
    if moved > 0 {
        return Err(already_moved());
    }

    let (title, summary) = (format!("Ticket : {}", ticket.reason), summary_of(&ticket));
    let new = NewCase {
        subject_user_id: Some(ticket.user_id.as_str()).filter(|id| !id.is_empty()),
        subject_name: &ticket.username,
        title: cut_text(&title, LONGEST_TITLE),
        summary: cut_text(&summary, LONGEST_SUMMARY),
        category: "SOUTIEN",
        severity: USUAL_SEVERITY,
        assignee_id: None,
        review_at: None,
        source: Some("TICKET"),
        ticket_id: Some(&ticket.id),
        tag_ids: Vec::new(),
    };
    new.check(&cell).await?;
    let transaction = db.begin().await?;
    let case_id = new.write(&transaction, &cell).await?;
    transaction.commit().await?;

    tell_opened(db, &cell, None);
    let details = format!(
        "Ticket {} transféré à la cellule (dossier {case_id}).",
        ticket.id
    );
    let action = "Transfert Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    let closes = sent.get("closeTicket").and_then(|closes| closes.as_bool());
    if closes == Some(true) && ticket.status != TicketStatus::Closed {
        let actor = Actor {
            id: cell.user_id(),
            username: cell.user_name(),
        };
        closing::close(&engine, &ticket.id, &actor).await?;
    }
    let answer = json!({ "caseId": case_id });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// What the cell reads of the ticket, in French as the bot writes it.
fn summary_of(ticket: &ticket::Model) -> String {
    let label = ticket.ticket_type_label.as_deref();
    let label = label
        .filter(|label| !label.is_empty())
        .unwrap_or("sans type");
    let mut summary = format!(
        "Ticket « {label} » ouvert par {}.\n\nMotif : {}",
        ticket.username, ticket.reason
    );
    if !ticket.description.is_empty() {
        summary.push_str("\n\n");
        summary.push_str(&ticket.description);
    }
    summary
}
