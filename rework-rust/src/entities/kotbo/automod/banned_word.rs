use runique::prelude::*;

model! {
    BannedWord,
    table: "banned_words",
    pk: id => Pk,
    {
        // null = global (visible par tous les serveurs, read-only dashboard)
        guild_id: text [nullable],
        word: text [required],
        // custom | racism | threat | sexual | lgbtphobia | etc.
        category: text [default: "custom"],
        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, word),
            (guild_id, enabled),
        ],
    },
}
