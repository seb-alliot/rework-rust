use runique::prelude::*;

// Lien entre deux cartes du serveur, d'une liste à l'autre : `from` BLOCKS,
// RELATES ou DUPLICATES `to`. Le sens inverse (« est bloquée par ») se lit
// depuis `to`.
model! {
    DoingListItemLink,
    table: "doing_list_item_links",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        from_id: Pk [required],
        to_id: Pk [required],
        kind: text [required, column: "type"],

        created_by_id: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: DoingListItem via from_id [cascade, cascade] as "doing_list_item_links_fromId_fkey",
        belongs_to: DoingListItem via to_id [cascade, cascade] as "doing_list_item_links_toId_fkey",
    },
    meta: {
        unique_together: [
            (from_id, to_id, kind) as "doing_list_item_links_fromId_toId_type_key",
        ],
        indexes: [
            (to_id) as "doing_list_item_links_toId_idx",
        ],
    },
}
