use runique::prelude::*;

model! {
    LevelRoleReward,
    table: "level_role_rewards",
    pk: id => Pk,
    {
        guild_id: text [required],
        level: int [required],
        role_id: text [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, level)],
    },
}
