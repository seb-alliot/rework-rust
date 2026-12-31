//! The note the staff keeps on a ticket, never shown to who opened it.
// Bot: ticketCloseRequestService.ts, `setStaffNote`.
use runique::prelude::*;

use base_database::db::now;
use base_writing::sent_values::cut_text;
use entities_support::ticket::{ActiveModel, Column, Entity};

const LONGEST_NOTE: usize = 1000;

/// Writes the note over the one before, and gives it as kept; an empty one removes it.
pub async fn write(
    db: &ADb,
    ticket_id: &str,
    note: &str,
    actor_id: &str,
) -> Result<Option<String>, DbErr> {
    let note = cut_text(note.trim(), LONGEST_NOTE);
    let note = (!note.is_empty()).then(|| note.to_string());
    let written = ActiveModel {
        staff_note_by_id: Set(note.as_ref().map(|_| actor_id.to_string())),
        staff_note_at: Set(note.as_ref().map(|_| now())),
        staff_note: Set(note.clone()),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(written)
        .filter(Column::Id.eq(ticket_id))
        .exec(db)
        .await?;
    Ok(note)
}
