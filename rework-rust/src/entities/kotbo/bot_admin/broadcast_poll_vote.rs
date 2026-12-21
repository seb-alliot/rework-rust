use runique::prelude::*;

// Un vote par personne et par sondage, tous serveurs confondus : revoter
// remplace le choix precedent.
model! {
    BroadcastPollVote,
    table: "broadcast_poll_votes",
    columns: camelCase,
    pk: (broadcast_id, user_id),
    {
        broadcast_id: Pk [required],
        user_id: text [required],
        guild_id: text [required],
        option_index: int [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: BroadcastLog via broadcast_id [cascade, cascade] as "broadcast_poll_votes_broadcastId_fkey",
    },
    meta: {
        indexes: [
            (broadcast_id, option_index) as "broadcast_poll_votes_broadcastId_optionIndex_idx",
        ],
    },
}
