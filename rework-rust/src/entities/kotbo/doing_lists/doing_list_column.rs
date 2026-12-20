use runique::prelude::*;

// Étape d'une liste (« À faire », « En revue »…), dans l'ordre de `position`.
model! {
    DoingListColumn,
    table: "doing_list_columns",
    pk: id => Pk,
    {
        list_id: Pk [required],
        guild_id: text [required],
        name: text [required],
        position: int [default: 0],
        // Nombre de cartes au plus dans l'étape ; nul = sans limite.
        wip_limit: int [nullable],
        // Une carte posée ici est terminée : sa tâche du planning passe à « fait ».
        is_done: bool [default: false],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: DoingList via list_id [cascade],
        has_many: DoingListItem via column_id as items,
    },
    meta: {
        indexes: [(list_id, position)],
    },
}
