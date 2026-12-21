use runique::prelude::*;

// Un message mis en avant (ou candidat déjà vu) et son highlight publié.
model! {
    StarboardEntry,
    table: "starboard_entries",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        // ── Message d'origine ──────────────────────────────────────────────────────
        channel_id: text [required],
        // Clé fonctionnelle : un highlight par message source.
        message_id: text [required],
        author_id: text [required],

        // ── Highlight publié ───────────────────────────────────────────────────────
        // Null tant que le seuil n'a pas été franchi, ou après retrait.
        star_message_id: text [nullable],
        star_channel_id: text [nullable],

        // Dernier décompte connu, sert à éviter les éditions inutiles.
        upvotes: int [default: 0],
        downvotes: int [default: 0],
        score: int [default: 0],

        // Score maximal atteint : garde une trace même après retrait du highlight.
        peak_score: int [default: 0],

        // ── Aperçu pour la galerie du dashboard ────────────────────────────────────
        // Début du texte du message, repris à chaque recalcul (le message peut être
        // modifié). Null pour un message sans texte.
        excerpt: text [nullable],
        // Première image du message. Les liens d'images de Discord expirent : la
        // galerie masque celle qui ne charge plus.
        image_url: text [nullable],

        posted_at: timestamp [nullable],

        // Retiré de la une par le staff : le message n'y revient plus, quels que
        // soient ses votes, tant que la décision n'est pas annulée.
        blocked_at: timestamp [nullable],
        blocked_by_id: text [nullable],

        // Premier passage à la une payé à l'auteur (gains, message privé). Remis à
        // null quand le staff retire le message : les gains sont alors repris.
        rewarded_at: timestamp [nullable],
        xp_granted: int [default: 0],
        coins_granted: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StarboardConfig via guild_id [cascade, cascade] as "starboard_entries_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, message_id) as "starboard_entries_guildId_messageId_key",
        ],
        indexes: [
            (guild_id, score) as "starboard_entries_guildId_score_idx",
            (guild_id, created_at) as "starboard_entries_guildId_createdAt_idx",
            (guild_id, peak_score) as "starboard_entries_guildId_peakScore_idx",
            (star_message_id) as "starboard_entries_starMessageId_idx",
            (author_id) as "starboard_entries_authorId_idx",
            (guild_id, author_id) as "starboard_entries_guildId_authorId_idx",
        ],
    },
}
