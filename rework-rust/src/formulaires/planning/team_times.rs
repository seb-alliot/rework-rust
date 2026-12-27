//! What the staff says of its free time: the polls that look for a date, and the hours
//! of the week each of them is free.
use form_shared::page_form::{
    Sent::{Number, Several, Words, WordsIfAny},
    page_form,
};

page_form!(
    /// A new poll. Its times are written on the server's clock.
    NewDatePoll,
    "new_date_poll",
    &[
        ("title", Words),
        ("kind", Words),
        ("durationMin", Number),
        ("slots", Several),
        ("inviteeIds", Several),
    ],
);

page_form!(
    /// A button of a poll: the time it is about is under the name of the answer, or
    /// under `slot` once it is the one picked.
    DatePollAnswer,
    "date_poll_answer",
    &[
        ("yes", WordsIfAny),
        ("maybe", WordsIfAny),
        ("no", WordsIfAny),
        ("slot", WordsIfAny),
    ],
);

page_form!(
    /// The hours a member is free, from Monday at midnight, in UTC.
    FreeHours,
    "free_hours",
    &[("cells", Several)],
);
