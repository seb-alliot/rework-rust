use runique::prelude::*;

model! {
    RpgInventoryItem,
    table: "rpg_inventory_items",
    columns: camelCase,
    pk: id => Pk,
    {
        rpg_profile_id: Pk [required],
        item_id: Pk [required],
        quantity: int [default: 1],
    },
    relations: {
        belongs_to: RpgProfile via rpg_profile_id [cascade, cascade] as "rpg_inventory_items_rpgProfileId_fkey",
        belongs_to: RpgItem via item_id [cascade, cascade] as "rpg_inventory_items_itemId_fkey",
    },
    meta: {
        unique_together: [
            (rpg_profile_id, item_id) as "rpg_inventory_items_rpgProfileId_itemId_key",
        ],
    },
}
