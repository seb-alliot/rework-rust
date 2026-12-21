use runique::prelude::*;

// XP de niveau et pièces gagnées, objets fabriqués et réactions reçues par jour. Table à part : une ligne de
// `MemberDailyStat` vaut « membre actif », or un gain peut toucher un inactif.
model! {
    MemberGainDailyStat,
    table: "member_gain_daily_stats",
    columns: camelCase,
    pk: (guild_id, user_id, date_key),
    {
        guild_id: text [required],
        user_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        xp_gained: int [default: 0],
        coins_gained: int [default: 0],
        items_crafted: int [default: 0],
        reactions_received: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_gain_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id, date_key) as "member_gain_daily_stats_userId_dateKey_idx",
            (date_key) as "member_gain_daily_stats_dateKey_idx",
        ],
    },
}
