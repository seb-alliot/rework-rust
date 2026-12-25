use runique::prelude::*;

model! {
    RpgDrop,
    table: "rpg_drops",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        amount: int [required],
        // COINS | XP | ITEM
        kind: text [required, column: "type"],
        // Si type = ITEM
        item_id: text [nullable],
        claimed: bool [default: false],
        claimed_by: text [nullable],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_drops_guildId_fkey",
    },
}
