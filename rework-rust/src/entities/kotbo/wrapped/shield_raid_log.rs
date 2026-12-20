use runique::prelude::*;

// Épisodes d'alerte : mode raid actif ou Shield au niveau 2 ou 1.
model! {
    ShieldRaidLog,
    table: "shield_raid_logs",
    pk: id => Pk,
    {
        guild_id: text [required],
        started_at: timestamp_tz [auto_now],
        ended_at: timestamp_tz [nullable],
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
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, started_at)],
    },
}
