use runique::prelude::*;

// Membres a qui l'ouverture de ticket est refusee. `expiresAt` vide = definitif.
model! {
    TicketBlacklist,
    table: "ticket_blacklist",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        username: text [nullable],
        reason: text [nullable],

        added_by_user_id: text [nullable],
        added_by_tag: text [nullable],

        // Un membre blackliste peut malgre tout demander la reouverture d'un de ses
        // anciens tickets quand ce drapeau est vrai : la blacklist ferme alors la
        // creation, pas le suivi d'un dossier deja ouvert.
        allow_reopen: bool [default: false],

        expires_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ticket_blacklist_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "ticket_blacklist_guildId_userId_key",
        ],
        indexes: [
            (guild_id, created_at) as "ticket_blacklist_guildId_createdAt_idx",
        ],
    },
}
