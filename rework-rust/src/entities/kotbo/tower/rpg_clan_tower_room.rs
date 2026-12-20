use runique::prelude::*;

// Salle conquise par un clan : gardien, élite, épreuve, sceau, prisonnier ou sortie. Elle reste
// vaincue pour tout le clan jusqu'à la fin de l'événement. `layoutKey` (voir `towerLayoutKey`)
// lie la salle à une carte : un étage redessiné en cours de semaine repart de zéro.
model! {
    RpgClanTowerRoom,
    table: "rpg_clan_tower_rooms",
    pk: id => Pk,
    {
        event_id: Pk [required],
        clan_id: text [required],
        floor: int [required],
        layout_key: text [required],
        room_id: text [required],
        user_id: text [required],
        conquered_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: RpgClanTowerEvent via event_id [cascade],
    },
    meta: {
        unique_together: [(event_id, clan_id, floor, layout_key, room_id) as "rpg_clan_tower_rooms_key"],
        indexes: [(event_id, clan_id, floor)],
    },
}
