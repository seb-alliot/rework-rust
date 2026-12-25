use runique::prelude::*;

// Une semaine de Tour de clan. Même graine pour tous les clans : ils gravissent les mêmes
// étages, variantes comprises, et leur classement se compare.
model! {
    RpgClanTowerEvent,
    table: "rpg_clan_tower_events",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        starts_at: timestamp [required],
        ends_at: timestamp [required],
        seed: int [required],
        // OPEN | CLOSED
        status: text [default: "OPEN"],
        announced_at: timestamp [nullable],
        closed_at: timestamp [nullable],
        // Bilan écrit à la clôture : classement, points versés par clan.
        results: json_binary [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_clan_tower_events_guildId_fkey",
        has_many: RpgClanTowerConquest via event_id as conquests,
        has_many: RpgClanTowerRoom via event_id as rooms,
    },
    meta: {
        unique_together: [
            (guild_id, starts_at) as "rpg_clan_tower_events_guildId_startsAt_key",
        ],
        indexes: [
            (guild_id, status) as "rpg_clan_tower_events_guildId_status_idx",
        ],
    },
}
