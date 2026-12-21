use runique::prelude::*;

// Image proche d'une image interdite, en attente de décision du staff.
model! {
    VisionReview,
    table: "vision_reviews",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        list_id: text [nullable],
        // Entrée du catalogue la plus proche.
        match_id: text [nullable],
        score: float [required],

        author_id: text [required],
        channel_id: text [required],
        // Message laissé en place en attendant la décision ; null s'il a été supprimé.
        message_id: text [nullable],
        sha256: text [required],
        fingerprint: text [required],
        thumb: text [nullable],

        // PENDING | CONFIRMED | DISMISSED
        status: text [default: "PENDING"],
        review_message_id: text [nullable],
        handled_by: text [nullable],
        handled_at: timestamp [nullable],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "vision_reviews_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status) as "vision_reviews_guildId_status_idx",
            (guild_id, sha256) as "vision_reviews_guildId_sha256_idx",
        ],
    },
}
