use runique::prelude::*;

// What a server used of each key, month by month.
model! {
    GuildAiUsage,
    table: "guild_ai_usage",
    columns: camelCase,
    pk: (guild_id, key_ref, month_key),
    {
        guild_id: text [required],
        // Id of a key of the server, or "kotbo" for the one of the instance.
        key_ref: text [required],
        month_key: text [required],
        count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_ai_usage_guildId_fkey",
    },
}
