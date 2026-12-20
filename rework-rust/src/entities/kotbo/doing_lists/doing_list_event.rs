use runique::prelude::*;

// Fil d'une carte : commentaires et historique (créée, déplacée, attribuée…).
model! {
    DoingListEvent,
    table: "doing_list_events",
    pk: id => Pk,
    {
        guild_id: text [required],
        item_id: Pk [required],
        actor_id: text [required],
        actor_name: text [required],
        // comment, created, moved, assigned, unassigned, updated, linked, unlinked
        kind: text [required],
        body: text [nullable],
        data: json [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: DoingListItem via item_id [cascade],
    },
    meta: {
        indexes: [(item_id, created_at)],
    },
}
