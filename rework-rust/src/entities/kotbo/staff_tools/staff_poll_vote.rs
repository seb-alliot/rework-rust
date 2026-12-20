use runique::prelude::*;

model! {
    StaffPollVote,
    table: "staff_poll_votes",
    pk: id => Pk,
    {
        poll_id: Pk [required],
        option_id: Pk [required],
        staff_user_id: Pk [required],
        weight: float [default: 1.0],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: StaffPoll via poll_id [cascade],
        belongs_to: StaffPollOption via option_id [cascade],
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        unique_together: [(poll_id, staff_user_id)],
    },
}
