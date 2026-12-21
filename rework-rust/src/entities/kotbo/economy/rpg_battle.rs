use runique::prelude::*;

model! {
    RpgBattle,
    table: "rpg_battles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        monster_id: Pk [required],
        monster_name: text [required],
        won: bool,

        damage_dealt: int [default: 0],
        damage_taken: int [default: 0],
        xp_earned: int [default: 0],
        coins_earned: int [default: 0],
        item_dropped: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_battles_guildId_fkey",
        belongs_to: RpgProfile via (guild_id, user_id) to (guild_id, user_id) [cascade, cascade] as "rpg_battles_guildId_userId_fkey",
        belongs_to: RpgMonster via monster_id [cascade, cascade] as "rpg_battles_monsterId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id) as "rpg_battles_guildId_userId_idx",
            (guild_id, created_at) as "rpg_battles_guildId_createdAt_idx",
        ],
    },
}
