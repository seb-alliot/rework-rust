use runique::prelude::*;

model! {
    RpgDrop,
    table: "rpg_drops",
    pk: id => Pk,
    {
        guild_id: text [required],
        amount: int [required],
        // COINS | XP | ITEM
        kind: text [required],
        // Si type = ITEM
        item_id: text [nullable],
        claimed: bool [default: false],
        claimed_by: text [nullable],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
}
