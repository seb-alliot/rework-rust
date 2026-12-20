use runique::prelude::*;

// Un vote par personne et par sondage, tous serveurs confondus : revoter
// remplace le choix precedent.
model! {
    BroadcastPollVote,
    table: "broadcast_poll_votes",
    pk: id => Pk,
    {
        broadcast_id: Pk [required],
        user_id: text [required],
        guild_id: text [required],
        option_index: int [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: BroadcastLog via broadcast_id [cascade],
    },
    meta: {
        unique_together: [(broadcast_id, user_id)],
        indexes: [(broadcast_id, option_index)],
    },
}
