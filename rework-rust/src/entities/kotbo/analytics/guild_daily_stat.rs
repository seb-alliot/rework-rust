use runique::prelude::*;

model! {
    GuildDailyStat,
    table: "guild_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key),
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],

        total_members: int [default: 0],
        online_members: int [default: 0],
        idle_members: int [default: 0],
        dnd_members: int [default: 0],
        offline_members: int [default: 0],
        total_bots: int [default: 0],
        total_humans: int [default: 0],

        messages_count: int [default: 0],
        reactions_count: int [default: 0],
        voice_minutes: int [default: 0],
        voice_sessions_count: int [default: 0],

        members_joined: int [default: 0],
        members_left: int [default: 0],

        sanctions_count: int [default: 0],
        warns_count: int [default: 0],
        kicks_count: int [default: 0],
        timeouts_count: int [default: 0],
        bans_count: int [default: 0],

        // Membres ayant envoyé >= 1 message
        active_members: int [default: 0],
        // Membres ayant rejoint >= 1 vocal
        active_voice_members: int [default: 0],

        // Pic de membres en ligne dans la journée
        peak_online: int [default: 0],
        // Pic de membres en vocal simultanément
        peak_voice: int [default: 0],

        // Membres portant le tag de ce serveur en fin de journée (null = non mesuré)
        tag_holders: int [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_daily_stats_guildId_fkey",
    },
}
