use runique::prelude::*;

// Minutes de vocal partagées par une paire de membres (`userIdA` < `userIdB`).
model! {
    VoiceCoPresenceDailyStat,
    table: "voice_co_presence_daily_stats",
    columns: camelCase,
    pk: (guild_id, user_id_a, user_id_b, date_key),
    {
        guild_id: text [required],
        user_id_a: text [required],
        user_id_b: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        minutes: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "voice_co_presence_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id_a) as "voice_co_presence_daily_stats_userIdA_idx",
            (user_id_b) as "voice_co_presence_daily_stats_userIdB_idx",
            (date_key) as "voice_co_presence_daily_stats_dateKey_idx",
        ],
    },
}
