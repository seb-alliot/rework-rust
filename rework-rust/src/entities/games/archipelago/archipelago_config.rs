use runique::prelude::*;

// Settings of the Archipelago game. A guild without a row plays with the defaults.
model! {
    ArchipelagoConfig,
    table: "archipelago_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // Size of the next seas: SMALL | MEDIUM | LARGE
        sea_size: text [default: "SMALL"],
        // Channel of the exploration milestones (null = where the game is played)
        announce_channel_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "archipelago_configs_guildId_fkey",
    },
}
