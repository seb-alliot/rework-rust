use runique::prelude::*;

// Answer of a member to a date poll.
model! {
    DatePollVote,
    table: "date_poll_votes",
    columns: camelCase,
    pk: id => Pk,
    {
        poll_id: Pk [required],
        user_id: text [required],
        // The slots answered yes, then maybe
        yes: array(timestamp) [nullable],
        maybe: array(timestamp) [nullable],
    },
    relations: {
        belongs_to: DatePoll via poll_id [cascade, cascade] as "date_poll_votes_pollId_fkey",
    },
    meta: {
        unique_together: [
            (poll_id, user_id) as "date_poll_votes_pollId_userId_key",
        ],
    },
}
