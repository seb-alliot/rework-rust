use runique::prelude::*;

// Recette d'artisanat : transforme des matériaux (drops de monstres, poissons…) en
// équipement. C'est ce qui donne une utilité aux butins ramassés en combat.
model! {
    RpgRecipe,
    table: "rpg_recipes",
    pk: id => Pk,
    {
        // null = recette globale fournie de base
        guild_id: text [nullable],
        result_item_id: Pk [required],
        // [{ itemName: string, quantity: number }]
        ingredients: json [required],
        coin_cost: int [default: 0],
        level_required: int [default: 1],
    },
    relations: {
        belongs_to: RpgItem via result_item_id [cascade],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id)],
    },
}
