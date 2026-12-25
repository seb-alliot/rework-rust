use runique::prelude::*;

// Une session vocale individuelle (un passage dans un salon vocal).
// Permet de détecter l'alternance de présence entre deux comptes
// (deux alts ne sont jamais en vocal en même temps).
model! {
    DcVoiceSession,
    table: "dc_voice_sessions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        channel_id: text [required],

        joined_at: timestamp [required],
        left_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dc_voice_sessions_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, joined_at) as "dc_voice_sessions_guildId_userId_joinedAt_idx",
            (guild_id, channel_id, joined_at) as "dc_voice_sessions_guildId_channelId_joinedAt_idx",
        ],
    },
}
