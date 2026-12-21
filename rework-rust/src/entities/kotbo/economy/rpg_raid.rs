use runique::prelude::*;

// Un raid par serveur et par semaine. Les caractéristiques du boss y sont recopiées à
// l'ouverture : modifier la fiche ou appliquer un palier de difficulté en pleine fenêtre
// changerait l'épreuve en cours de route, et les équipes qui ont frappé en premier
// n'auraient pas couru la même course que les suivantes.
model! {
    RpgRaid,
    table: "rpg_raids",
    columns: camelCase,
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
        boss_spells: json_binary [default: "[]"],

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

        opens_at: timestamp [required],
        closes_at: timestamp [required],
        announced_at: timestamp [nullable],
        resolved_at: timestamp [nullable],

        announce_channel_id: text [nullable],
        announce_message_id: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_raids_guildId_fkey",
        belongs_to: RpgRaidBoss via boss_id [set_null, cascade] as "rpg_raids_bossId_fkey",
        has_many: RpgRaidTeam via raid_id as teams,
        has_many: RpgRaidBonus via raid_id as bonuses,
    },
    meta: {
        indexes: [
            (guild_id, opens_at) as "rpg_raids_guildId_opensAt_idx",
            (guild_id, status) as "rpg_raids_guildId_status_idx",
        ],
    },
}
