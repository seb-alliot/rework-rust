use runique::prelude::*;

model! {
    RpgRaidBoss,
    table: "rpg_raid_bosses",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [required],
        emoji: text [default: "🐲"],

        level: int [default: 20],
        attack: int [default: 60],
        defense: int [default: 35],
        speed: int [default: 20],

        // Sorts du boss : [{ id, name, emoji, cooldownTurns, effect: { ... } }].
        // Lus par le moteur de combat, qui ne connaît aucun sort en particulier.
        spells: json [default: "[]"],

        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: RpgRaid via boss_id as raids,
    },
    meta: {
        unique_together: [(guild_id, name)],
    },
}
