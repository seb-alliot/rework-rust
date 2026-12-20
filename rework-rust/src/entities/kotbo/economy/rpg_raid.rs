use runique::prelude::*;

// Un raid par serveur et par semaine. Les caractéristiques du boss y sont recopiées à
// l'ouverture : modifier la fiche ou appliquer un palier de difficulté en pleine fenêtre
// changerait l'épreuve en cours de route, et les équipes qui ont frappé en premier
// n'auraient pas couru la même course que les suivantes.
model! {
    RpgRaid,
    table: "rpg_raids",
    pk: id => Pk,
    {
        guild_id: text [required],
        boss_id: Pk [nullable],

        // SCHEDULED | OPEN | RESOLVED
        status: text [default: "SCHEDULED"],
        team_mode: text [default: "CLAN"],

        boss_name: text [required],
        boss_emoji: text [required],
        boss_level: int [required],
        boss_attack: int [required],
        boss_defense: int [required],
        boss_speed: int [required],
        boss_spells: json [default: "[]"],

        health_per_member: int [required],
        health_floor: int [required],
        health_cap: int [required],
        assaults_per_member: int [required],
        // Plafond d'assauts achetables par membre, figé à l'ouverture comme le reste : une
        // potion bue en pleine fenêtre doit valoir ce que le serveur annonçait au départ.
        bought_assaults_max: int [default: 3],
        // Figée à l'ouverture comme le reste : une équipe qui a frappé toute la nuit doit
        // toucher ce que le serveur annonçait, pas ce qu'il a réglé depuis.
        consolation_share: int [default: 25],
        energy_cost: int [required],

        xp_reward: int [required],
        coin_reward: int [required],
        clan_points: int [required],

        opens_at: timestamp_tz [required],
        closes_at: timestamp_tz [required],
        announced_at: timestamp_tz [nullable],
        resolved_at: timestamp_tz [nullable],

        announce_channel_id: text [nullable],
        announce_message_id: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: RpgRaidBoss via boss_id [set_null],
        has_many: RpgRaidTeam via raid_id as teams,
        has_many: RpgRaidBonus via raid_id as bonuses,
    },
    meta: {
        indexes: [
            (guild_id, opens_at),
            (guild_id, status),
        ],
    },
}
