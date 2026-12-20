use runique::prelude::*;

model! {
    StaffPoll,
    table: "staff_polls",
    pk: id => Pk,
    enums: {
        PollStatus: [
            Open = "OPEN",
            Closed = "CLOSED",
        ],
    },
    {
        guild_id: text [required],
        author_user_id: Pk [required],
        title: text [required],
        description: text [nullable],
        is_anonymous: bool [default: true],
        closes_at: timestamp_tz [nullable],
        status: choice [enum(PollStatus), default: "OPEN"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: StaffMember via author_user_id [cascade],
        has_many: StaffPollOption via poll_id as options,
        has_many: StaffPollVote via poll_id as votes,
    },
    meta: {
        indexes: [(guild_id, status)],
    },
}
