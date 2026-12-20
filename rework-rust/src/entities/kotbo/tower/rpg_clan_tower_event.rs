use runique::prelude::*;

// Une semaine de Tour de clan. Même graine pour tous les clans : ils gravissent les mêmes
// étages, variantes comprises, et leur classement se compare.
model! {
    RpgClanTowerEvent,
    table: "rpg_clan_tower_events",
    pk: id => Pk,
    {
        guild_id: text [required],
        starts_at: timestamp_tz [required],
        ends_at: timestamp_tz [required],
        seed: int [required],
        // OPEN | CLOSED
        status: text [default: "OPEN"],
        announced_at: timestamp_tz [nullable],
        closed_at: timestamp_tz [nullable],
        // Bilan écrit à la clôture : classement, points versés par clan.
        results: json [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: RpgClanTowerConquest via event_id as conquests,
        has_many: RpgClanTowerRoom via event_id as rooms,
    },
    meta: {
        unique_together: [(guild_id, starts_at)],
        indexes: [(guild_id, status)],
    },
}
