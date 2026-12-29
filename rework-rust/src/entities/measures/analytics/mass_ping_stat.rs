use runique::prelude::*;

// What follows a mass mention: the hour after, compared with the hour before. Written an
// hour later. The "before" columns stay null when the bot wasn't watching yet.
model! {
    MassPingStat,
    table: "mass_ping_stats",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // The parent channel for a thread.
        channel_id: text [required],
        author_id: text [required],
        // everyone | here | role
        kind: text [required],
        sent_at: timestamp [required],

        messages_before: int [nullable],
        messages_after: int [required],
        // Distinct authors.
        active_before: int [nullable],
        active_after: int [required],
        leaves_before: int [nullable],
        leaves_after: int [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "mass_ping_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, sent_at) as "mass_ping_stats_guildId_sentAt_idx",
        ],
    },
}
