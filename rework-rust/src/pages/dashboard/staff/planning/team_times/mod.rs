//! What helps the staff find a time: the polls about a date and the hours each one is
//! free. Both open over the planning.
pub mod availability;
pub mod date_polls;

use runique::prelude::*;

use super::answer::Staff;

/// Someone to pick, by their Discord id.
#[derive(Serialize)]
pub struct Pick {
    id: String,
    name: String,
}

fn picks(staff: &Staff) -> impl Iterator<Item = Pick> {
    staff.members.iter().map(|person| Pick {
        id: person.user_id.clone(),
        name: person.name(),
    })
}
