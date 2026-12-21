use runique::prelude::*;

model! {
    RpgFishCatch,
    table: "rpg_fish_catches",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        fish_name: text [required],
        fish_emoji: text [required],
        // COMMON | UNCOMMON | RARE | EPIC | LEGENDARY
        rarity: text [required],
        value: int [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_fish_catches_guildId_fkey",
        belongs_to: RpgProfile via (guild_id, user_id) to (guild_id, user_id) [cascade, cascade] as "rpg_fish_catches_guildId_userId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id) as "rpg_fish_catches_guildId_userId_idx",
            (guild_id, created_at) as "rpg_fish_catches_guildId_createdAt_idx",
        ],
    },
}
