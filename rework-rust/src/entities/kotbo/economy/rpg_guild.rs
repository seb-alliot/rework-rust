use runique::prelude::*;

model! {
    RpgGuild,
    table: "rpg_guilds",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [nullable],
        emoji: text [default: "🛡️"],
        // Discord UserId du créateur
        owner_id: text [required],

        level: int [default: 1],
        xp: int [default: 0],
        treasury: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: RpgProfile via rpg_guild_id as members,
        has_many: RpgGuildBuilding via rpg_guild_id as buildings,
    },
    meta: {
        unique_together: [(guild_id, name)],
    },
}
