use runique::prelude::*;

// Étage conquis par un clan pendant un événement : le premier de ses membres à le franchir.
// Un étage ne se conquiert qu'une fois par clan.
model! {
    RpgClanTowerConquest,
    table: "rpg_clan_tower_conquests",
    pk: id => Pk,
    {
        event_id: Pk [required],
        clan_id: text [required],
        floor: int [required],
        user_id: text [required],
        conquered_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: RpgClanTowerEvent via event_id [cascade],
    },
    meta: {
        unique_together: [(event_id, clan_id, floor)],
        indexes: [(event_id, clan_id)],
    },
}
