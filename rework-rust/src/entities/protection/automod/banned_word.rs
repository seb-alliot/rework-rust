use runique::prelude::*;

model! {
    BannedWord,
    table: "banned_words",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global (visible par tous les serveurs, read-only dashboard)
        guild_id: text [nullable],
        word: text [required],
        // custom | racism | threat | sexual | lgbtphobia | etc.
        category: text [default: "custom"],
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "banned_words_guildId_fkey",
    },
    meta: {
        // Two sends of the same word at once: the database keeps one.
        unique_together: [
            (guild_id, word) as "banned_words_guildId_word_key",
            // Two empty servers are different to a unique index: this one covers
            // the words of every server.
            (word) where (guild_id isnull) as "banned_words_global_word_unique",
        ],
        indexes: [
            (guild_id, enabled) as "banned_words_guildId_enabled_idx",
        ],
    },
}
