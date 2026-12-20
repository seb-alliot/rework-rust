use runique::prelude::*;

// Rôles pris et retirés depuis les panneaux de rôles-boutons, par jour, menu et
// rôle. Seuls les clics comptent. Suit Guild.analyticsEnabled. `menuId` n'est
// pas une clé étrangère : un menu supprimé garde ses clics passés.
model! {
    ReactionRoleDailyStat,
    table: "reaction_role_daily_stats",
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        menu_id: text [required],
        role_id: text [required],

        added: int [default: 0],
        removed: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, date_key, menu_id, role_id) as "reaction_role_daily_stats_key"],
    },
}
