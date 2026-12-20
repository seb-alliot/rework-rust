use runique::prelude::*;

model! {
    RpgInventoryItem,
    table: "rpg_inventory_items",
    pk: id => Pk,
    {
        rpg_profile_id: Pk [required],
        item_id: Pk [required],
        quantity: int [default: 1],
    },
    relations: {
        belongs_to: RpgProfile via rpg_profile_id [cascade],
        belongs_to: RpgItem via item_id [cascade],
    },
    meta: {
        unique_together: [(rpg_profile_id, item_id)],
    },
}
