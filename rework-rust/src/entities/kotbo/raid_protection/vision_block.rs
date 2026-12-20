use runique::prelude::*;

// Historique des images bloquées par Kotbo Vision (une ligne par blocage).
model! {
    VisionBlock,
    table: "vision_blocks",
    pk: id => Pk,
    {
        guild_id: text [required],
        author_id: text [required],
        channel_id: text [required],
        list_id: text [nullable],
        // Entrée du catalogue reconnue ; null pour une image inédite détectée par OCR.
        match_id: text [nullable],
        // CATALOG (reconnue) | OCR (inédite, auto-indexée)
        kind: text [required],
        similarity: float [nullable],
        sanction: text [required],
        reason: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, author_id),
        ],
    },
}
