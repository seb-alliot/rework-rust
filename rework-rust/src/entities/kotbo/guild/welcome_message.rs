use runique::prelude::*;

// Welcome message that can still be deleted if the member leaves quickly.
model! {
    WelcomeMessage,
    table: "welcome_messages",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        channel_id: text [required],
        message_id: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "welcome_messages_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "welcome_messages_guildId_createdAt_idx",
        ],
    },
}
