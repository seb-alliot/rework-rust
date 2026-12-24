//! What is written over the planning: `/dashboard/{guild_id}/planning`. Its reminders
//! are in `planning_reminders`, the rights on its calls in `staff`.
//!
//! The times go as they are written, on the server's clock or in the zone of a meeting:
//! each `body` is given what reads them. The bot checks what it is sent.
mod item_move;
mod meeting_answer;
mod meeting_details;
mod meeting_removal;
mod new_absence;
mod new_call;
mod new_server_event;
mod new_task;
mod repetition;

use runique::prelude::*;

pub use item_move::ItemMove;
pub use meeting_answer::MeetingAnswer;
pub use meeting_details::MeetingDetails;
pub use meeting_removal::MeetingRemoval;
pub use new_absence::NewAbsence;
pub use new_call::NewCall;
pub use new_server_event::NewServerEvent;
pub use new_task::NewTask;
pub use repetition::MOST_TIMES;

/// Fields sent as they are written.
fn plain_fields(form: &mut Forms, names: &[&str]) {
    for name in names {
        form.field(&TextField::plaintext(name));
    }
}
