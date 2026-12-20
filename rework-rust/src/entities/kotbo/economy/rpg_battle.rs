use runique::prelude::*;

model! {
    RpgBattle,
    table: "rpg_battles",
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

        created_at: timestamp_tz [auto_now],

        profile_id: Pk [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: RpgProfile via profile_id [cascade],
        belongs_to: RpgMonster via monster_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id),
            (guild_id, created_at),
        ],
    },
}
