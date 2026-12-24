use runique::prelude::*;

model! {
    BotErrorLog,
    table: "bot_error_logs",
    columns: camelCase,
    pk: id => Pk,
    {
        message: text [required],
        stack: text [nullable],
        // ex: "Command /algo", "Event messageCreate"
        source: text [nullable],
        // Context of the event or request, when there is one.
        guild_id: text [nullable],
        user_id: text [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "bot_error_logs_guildId_createdAt_idx",
        ],
    },
}
