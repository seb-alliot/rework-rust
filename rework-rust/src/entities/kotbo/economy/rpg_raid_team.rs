use runique::prelude::*;

// Instance du boss pour une équipe. `teamKey` est l'identifiant du clan ou de la guilde
// RPG selon le mode ; le nom et l'effectif sont recopiés à l'engagement, un clan renommé
// ou vidé en cours de route ne devant pas réécrire l'histoire du raid.
model! {
    RpgRaidTeam,
    table: "rpg_raid_teams",
    columns: camelCase,
    pk: id => Pk,
    {
        raid_id: Pk [required],

        team_key: text [required],
        team_name: text [required],
        member_count: int [required],

        total_health: int [required],
        remaining_health: int [required],
        defeated_at: timestamp [nullable],
        rewarded_at: timestamp [nullable],
    },
    relations: {
        belongs_to: RpgRaid via raid_id [cascade, cascade] as "rpg_raid_teams_raidId_fkey",
        has_many: RpgRaidAssault via raid_team_id as assaults,
    },
    meta: {
        unique_together: [
            (raid_id, team_key) as "rpg_raid_teams_raidId_teamKey_key",
        ],
    },
}
