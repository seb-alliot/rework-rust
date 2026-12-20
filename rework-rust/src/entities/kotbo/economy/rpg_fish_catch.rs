use runique::prelude::*;

model! {
    RpgFishCatch,
    table: "rpg_fish_catches",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        fish_name: text [required],
        fish_emoji: text [required],
        // COMMON | UNCOMMON | RARE | EPIC | LEGENDARY
        rarity: text [required],
        value: int [required],

        created_at: timestamp_tz [auto_now],

        profile_id: Pk [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: RpgProfile via profile_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id),
            (guild_id, created_at),
        ],
    },
}
