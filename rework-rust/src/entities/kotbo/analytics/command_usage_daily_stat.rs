use runique::prelude::*;

// Usage des commandes slash, par jour, commande (avec sous-commande) et membre.
// Suit Guild.analyticsEnabled. Remplace, pour Analytics, le cumul sans date de
// dashboard_command_usages.
model! {
    CommandUsageDailyStat,
    table: "command_usage_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, command_name, user_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        // « rank », « ticket ouvrir »
        command_name: text [required],
        user_id: text [required],

        uses: int [default: 0],
        errors: int [default: 0],
        total_ms: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "command_usage_daily_stats_guildId_fkey",
    },
}
