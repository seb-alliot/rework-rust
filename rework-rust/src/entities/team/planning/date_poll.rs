use runique::prelude::*;

// Date poll: the staff answers yes, maybe or nothing to each proposed slot.
model! {
    DatePoll,
    table: "date_polls",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        description: text [nullable],
        // MEETING | CALL: what closing it creates in the planning
        kind: text [required],
        duration_min: int [default: 60],
        // The proposed slots
        slots: array(timestamp) [nullable],
        // Discord id of the creator
        creator_id: text [required],
        // Discord ids invited to vote
        invitee_ids: array(text) [nullable, default: []],
        // OPEN | CLOSED
        status: text [default: "OPEN"],
        chosen_slot: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "date_polls_guildId_fkey",
        has_many: DatePollVote via poll_id as votes,
    },
    meta: {
        indexes: [
            (guild_id, status) as "date_polls_guildId_status_idx",
        ],
    },
}
