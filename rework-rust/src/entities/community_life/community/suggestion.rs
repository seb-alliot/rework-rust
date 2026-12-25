use runique::prelude::*;

model! {
    Suggestion,
    table: "suggestions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        username: text [required],
        content: text [required],
        // PENDING, APPROVED, IN_PROGRESS, REJECTED, IMPLEMENTED
        status: text [default: "PENDING"],
        channel_id: text [nullable],
        message_id: text [nullable],
        response_text: text [nullable],
        responded_by_id: text [nullable],
        responded_at: timestamp [nullable],

        // Array of User IDs
        upvoters: array(text) [nullable, default: []],
        // Array of User IDs
        downvoters: array(text) [nullable, default: []],

        // Titre facultatif, saisi dans la fenêtre de proposition.
        title: text [nullable],
        // Fil de discussion ouvert sous le message, quand le serveur en crée.
        thread_id: text [nullable],
        // Premier passage du seuil de votes : la suggestion reste signalée même si
        // des votes partent ensuite.
        threshold_reached_at: timestamp [nullable],
        // Catégorie choisie parmi celles du serveur, figée à la proposition.
        category: text [nullable],
        // Récompense réellement versée à l'auteur, reprise si la décision favorable
        // est annulée ou la suggestion supprimée.
        xp_granted: int [default: 0],
        coins_granted: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // La liste du tableau de bord filtre sur le serveur et trie par date : sans
        // index, elle parcourait les suggestions de tous les serveurs a chaque appel.
        // File d'attente et filtre par statut du dashboard.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "suggestions_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "suggestions_guildId_createdAt_idx",
            (guild_id, status, created_at) as "suggestions_guildId_status_createdAt_idx",
        ],
    },
}
