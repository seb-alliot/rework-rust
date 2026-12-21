use runique::prelude::*;

// Agrégats par heure (UTC) et par salon. Jamais de contenu.
model! {
    AegisHourlyStat,
    table: "aegis_hourly_stats",
    columns: camelCase,
    pk: (guild_id, date_key, hour, channel_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD (UTC)
        date_key: text [required],
        // 0-23 (UTC)
        hour: int [required],
        channel_id: text [required],

        analyzed: int [default: 0],
        // au-dessus du seuil de revue
        toxic: int [default: 0],
        // au-dessus du seuil d'action automatique
        severe: int [default: 0],
        // somme des scores × 1000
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
        belongs_to: Guild via guild_id [cascade, cascade] as "aegis_hourly_stats_guildId_fkey",
    },
}
