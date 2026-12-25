use runique::prelude::*;

model! {
    TicketSatisfaction,
    table: "ticket_satisfactions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        ticket_id: text [required],
        // Membre qui donne son avis
        user_id: text [required],
        // Staff qui a géré le ticket
        staff_id: text [nullable],

        // 1-5
        rating: int [required],
        comment: text [nullable],
        responded_at: timestamp [auto_now],

        // Question facultative en attente de réponse dans les DM du membre. Ces trois
        // champs sont posés à l'affichage du bouton et remis à null dès qu'il est
        // résolu (commentaire, refus ou expiration) : ils survivent à un redémarrage
        // du bot, que le minuteur en mémoire ne ferait pas.
        comment_prompt_channel_id: text [nullable],
        comment_prompt_message_id: text [nullable],
        comment_prompt_expires_at: timestamp [nullable],

        // Message publié dans le salon des avis. Conservé pour pouvoir l'éditer quand
        // le commentaire arrive après la note, et pour ne jamais publier deux fois.
        review_log_channel_id: text [nullable],
        review_log_message_id: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ticket_satisfactions_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, ticket_id, user_id) as "ticket_satisfactions_guildId_ticketId_userId_key",
        ],
        indexes: [
            (guild_id, staff_id) as "ticket_satisfactions_guildId_staffId_idx",
            (guild_id, created_at) as "ticket_satisfactions_guildId_createdAt_idx",
            (comment_prompt_expires_at) as "ticket_satisfactions_commentPromptExpiresAt_idx",
        ],
    },
}
