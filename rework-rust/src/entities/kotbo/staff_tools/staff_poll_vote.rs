use runique::prelude::*;

model! {
    StaffPollVote,
    table: "staff_poll_votes",
    columns: camelCase,
    pk: id => Pk,
    {
        poll_id: Pk [required],
        option_id: Pk [required],
        staff_user_id: Pk [required],
        weight: float [default: 1.0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: StaffPoll via poll_id [cascade, cascade] as "staff_poll_votes_pollId_fkey",
        belongs_to: StaffPollOption via option_id [cascade, cascade] as "staff_poll_votes_optionId_fkey",
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_poll_votes_staffUserId_fkey",
    },
    meta: {
        unique_together: [
            (poll_id, staff_user_id) as "staff_poll_votes_pollId_staffUserId_key",
        ],
    },
}
