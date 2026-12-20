use runique::prelude::*;

// XP de niveau et pièces gagnées, objets fabriqués et réactions reçues par jour. Table à part : une ligne de
// `MemberDailyStat` vaut « membre actif », or un gain peut toucher un inactif.
model! {
    MemberGainDailyStat,
    table: "member_gain_daily_stats",
    pk: id => Pk,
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
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, date_key)],
        indexes: [
            (user_id, date_key),
            (date_key),
        ],
    },
}
