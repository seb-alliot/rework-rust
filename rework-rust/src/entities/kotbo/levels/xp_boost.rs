use runique::prelude::*;

// Period during which every XP gain is multiplied. Two periods that overlap
// don't add up.
model! {
    XpBoost,
    table: "xp_boosts",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        multiplier: float [required],
        starts_at: timestamp [required],
        // Excluded: the boost is over at this time
        ends_at: timestamp [required],
        label: text [nullable],
        // Personal boost (birthday gift); null = the whole guild
        user_id: text [nullable],

        // Channel of the start and end announcements; null = none
        announce_channel_id: text [nullable],
        // Set once announced, to announce only once
        start_announced_at: timestamp [nullable],
        end_announced_at: timestamp [nullable],

        created_by_id: text [nullable],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "xp_boosts_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, ends_at) as "xp_boosts_guildId_endsAt_idx",
            (ends_at) as "xp_boosts_endsAt_idx",
        ],
    },
}
