use runique::prelude::*;

model! {
    StaffPoll,
    table: "staff_polls",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        PollStatus as "PollStatus": [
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
        closes_at: timestamp [nullable],
        status: choice [enum(PollStatus), default: "OPEN"],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_polls_guildId_fkey",
        belongs_to: StaffMember via author_user_id [cascade, cascade] as "staff_polls_authorUserId_fkey",
        has_many: StaffPollOption via poll_id as options,
        has_many: StaffPollVote via poll_id as votes,
    },
    meta: {
        indexes: [
            (guild_id, status) as "staff_polls_guildId_status_idx",
        ],
    },
}
