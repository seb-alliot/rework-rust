use runique::prelude::*;

// Fil d'une carte : commentaires et historique (créée, déplacée, attribuée…).
model! {
    DoingListEvent,
    table: "doing_list_events",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        item_id: Pk [required],
        actor_id: text [required],
        actor_name: text [required],
        // comment, created, moved, assigned, unassigned, updated, linked, unlinked
        kind: text [required],
        body: text [nullable],
        data: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: DoingListItem via item_id [cascade, cascade] as "doing_list_events_itemId_fkey",
    },
    meta: {
        indexes: [
            (item_id, created_at) as "doing_list_events_itemId_createdAt_idx",
        ],
    },
}
