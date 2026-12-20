use runique::prelude::*;

// Une session vocale individuelle (un passage dans un salon vocal).
// Permet de détecter l'alternance de présence entre deux comptes
// (deux alts ne sont jamais en vocal en même temps).
model! {
    DcVoiceSession,
    table: "dc_voice_sessions",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        channel_id: text [required],

        joined_at: timestamp_tz [required],
        left_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id, joined_at),
            (guild_id, channel_id, joined_at),
        ],
    },
}
