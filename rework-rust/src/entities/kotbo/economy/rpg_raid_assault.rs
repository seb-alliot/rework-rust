use runique::prelude::*;

model! {
    RpgRaidAssault,
    table: "rpg_raid_assaults",
    pk: id => Pk,
    {
        raid_team_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],

        damage: int [default: 0],
        killing_blow: bool [default: false],
        survived: bool [default: true],

        created_at: timestamp_tz [auto_now],

        // Le palmarès du serveur agrège les assauts par membre, sans passer par le raid.
    },
    relations: {
        belongs_to: RpgRaidTeam via raid_team_id [cascade],
    },
    meta: {
        indexes: [
            (raid_team_id, user_id),
            (guild_id, user_id),
        ],
    },
}
