//! `/api/public/tickets`: the support asked without Discord. A visitor opens
//! a ticket from the server's web form and answers through the link they were
//! given; a mail relay hands over the messages sent to the server's address.
//! The staff reads and answers them from the dashboard.
//! In `github`, the issue the staff makes of a ticket.
pub mod github;
mod received_mail;
pub mod shown;
mod web_form;

use runique::{
    axum::body::Bytes,
    prelude::{serde_json::Value, *},
    translation::t,
};

use base_database::db::now;
use base_web::response::Failure;
use entities_support::{
    ticket::{self, TicketStatus},
    ticket_web_message as message,
};

pub use received_mail::receive_mail;
pub use web_form::{answer, open};

/// The subject kept for a mail that has none.
const USUAL_SUBJECT: &str = "Demande par e-mail";

/// Written in the ticket under what the visitor says their account is.
const DECLARED_ACCOUNT: &str = "ID Discord déclaré (non vérifié) : ";

const LONGEST_SUBJECT: usize = 200;

const LONGEST_MESSAGE: usize = 4000;

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the tickets are valid")
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// What was sent, `null` for what isn't JSON.
fn sent_body(body: &Bytes) -> Value {
    serde_json::from_slice(body).unwrap_or_default()
}

/// A message of the one who asked, written to the ticket.
fn said_by_asker(
    ticket_id: &str,
    name: &str,
    email: Option<&str>,
    source: &str,
    content: &str,
) -> message::ActiveModel {
    message::ActiveModel {
        ticket_id: Set(ticket_id.to_string()),
        author_name: Set(name.to_string()),
        author_email: Set(email.map(String::from)),
        is_staff: Set(false),
        source: Set(source.to_string()),
        content: Set(content.to_string()),
        ..Default::default()
    }
}

/// The asker spoke last: the ticket waits for the staff, and opens again if it
/// was closed.
async fn waits_for_staff<C: ConnectionTrait>(
    db: &C,
    ticket_id: &str,
    status: TicketStatus,
) -> Result<(), DbErr> {
    let mut changes = ticket::ActiveModel {
        id: Set(ticket_id.to_string()),
        last_member_message_at: Set(Some(now())),
        ..Default::default()
    };
    if status == TicketStatus::Closed {
        changes.status = Set(TicketStatus::Open);
        changes.closed_at = Set(None);
    }
    changes.update(db).await?;
    Ok(())
}
