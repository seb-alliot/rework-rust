//! What helps the staff find a time: the polls about a date and the hours each one is
//! free. Both open over the planning.
pub mod availability;
pub mod date_polls;

use super::answer::{Named, Staff};

/// Everyone, by their Discord id.
fn picks(staff: &Staff) -> impl Iterator<Item = Named<'_>> {
    staff.members.iter().map(|person| Named {
        id: &person.user_id,
        name: person.name(),
    })
}
