use runique::prelude::*;

model! {
    StaffPollOption,
    table: "staff_poll_options",
    columns: camelCase,
    pk: id => Pk,
    {
        poll_id: Pk [required],
        text: text [required],
        sort_order: int [default: 0],
    },
    relations: {
        belongs_to: StaffPoll via poll_id [cascade, cascade] as "staff_poll_options_pollId_fkey",
        has_many: StaffPollVote via option_id as votes,
    },
}
