use runique::prelude::*;

// Épisodes d'alerte : mode raid actif ou Shield au niveau 2 ou 1.
model! {
    ShieldRaidLog,
    table: "shield_raid_logs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        started_at: timestamp [auto_now],
        ended_at: timestamp [nullable],
        // AUTO | MANUAL | SHIELD
        reason: text [required],
        // LOCK | CAPTCHA | KICK
        action: text [required],
        // niveau le plus grave atteint (1 = le pire)
        shield_level: int [required],
        // arrivées expulsées ou bannies pendant l'épisode
        refused_count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "shield_raid_logs_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, started_at) as "shield_raid_logs_guildId_startedAt_idx",
        ],
    },
}
