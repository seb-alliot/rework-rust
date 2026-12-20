use runique::prelude::*;

// Lien entre deux cartes du serveur, d'une liste à l'autre : `from` BLOCKS,
// RELATES ou DUPLICATES `to`. Le sens inverse (« est bloquée par ») se lit
// depuis `to`.
model! {
    DoingListItemLink,
    table: "doing_list_item_links",
    pk: id => Pk,
    {
        guild_id: text [required],
        from_id: Pk [required],
        to_id: Pk [required],
        kind: text [required],

        created_by_id: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: DoingListItem via from_id [cascade],
        belongs_to: DoingListItem via to_id [cascade],
    },
    meta: {
        unique_together: [(from_id, to_id, kind)],
        indexes: [(to_id)],
    },
}
