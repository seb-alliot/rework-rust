use runique::prelude::*;

model! {
    LevelRoleReward,
    table: "level_role_rewards",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        level: int [required],
        role_id: text [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "level_role_rewards_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, level) as "level_role_rewards_guildId_level_key",
        ],
    },
}
