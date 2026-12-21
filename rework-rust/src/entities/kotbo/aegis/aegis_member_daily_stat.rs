use runique::prelude::*;

// Agrégats par jour (UTC) et par membre, pour sa fiche. Jamais de contenu.
model! {
    AegisMemberDailyStat,
    table: "aegis_member_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, user_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD (UTC)
        date_key: text [required],
        user_id: text [required],

        analyzed: int [default: 0],
        toxic: int [default: 0],
        toxicity_milli: int [default: 0],

        emotion_analyzed: int [default: 0],
        joy: int [default: 0],
        sad: int [default: 0],
        anger: int [default: 0],
        fear: int [default: 0],
        surprise: int [default: 0],
        neutral: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "aegis_member_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, date_key) as "aegis_member_daily_stats_guildId_userId_dateKey_idx",
        ],
    },
}
