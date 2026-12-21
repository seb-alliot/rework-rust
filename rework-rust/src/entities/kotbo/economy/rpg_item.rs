use runique::prelude::*;

model! {
    RpgItem,
    table: "rpg_items",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global (item par défaut du bot)
        guild_id: text [nullable],
        name: text [required],
        description: text [required],
        emoji: text [default: "📦"],
        // Famille de l'objet. Liste de reference : RPG_ITEM_TYPES dans @kotbo/contracts.
        // WEAPON | ARMOR | ACCESSORY | POTION | MATERIAL | SCROLL | QUEST
        kind: text [required, column: "type"],

        // Statistiques d'équipement/utilisation
        atk_bonus: int [default: 0],
        def_bonus: int [default: 0],
        spd_bonus: int [default: 0],
        // PV maximum accordés par l'objet (accessoires surtout)
        hp_bonus: int [default: 0],
        hp_restore: int [default: 0],
        energy_restore: int [default: 0],
        // Assauts de raid rendus à la consommation, en plus du quota de la semaine. La potion
        // ne se boit que pendant une fenêtre ouverte : le bonus vaut pour ce raid et meurt avec.
        raid_assault_bonus: int [default: 0],

        // Parchemin d'enchantement : identifiant du catalogue `rpgEnchantments.ts` posé par
        // cet objet, et palier accordé. Renseignés uniquement pour `type = "SCROLL"`.
        enchant_id: text [nullable],
        enchant_tier: int [default: 1],

        // Rareté et niveau requis
        // COMMON | UNCOMMON | RARE | EPIC | LEGENDARY
        rarity: text [default: "COMMON"],
        level_required: int [default: 0],

        // Récompenses versées par les modules voisins à la consommation. Un objet qui en
        // porte disparaît de la boutique tant que le module correspondant est éteint : sans
        // ça, la boutique vendrait de l'XP à un serveur qui n'a pas de niveaux.
        level_xp_reward: int [default: 0],
        clan_points_reward: int [default: 0],

        // Prix d'achat en boutique
        price: int [default: 0],
        purchasable: bool [default: true],
        // Autorise le tirage de cet objet au marché noir. Les objets qui vendent une
        // récompense de module en sortent par défaut : leur prix est un prix, pas une
        // base de négociation à -50 %.
        black_market_eligible: bool [default: true],
        // Autorise le démantèlement de l'objet contre une partie des matériaux de sa recette.
        // Sans recette, l'objet ne se démantèle de toute façon pas.
        salvageable: bool [default: true],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_items_guildId_fkey",
        has_many: RpgBlackMarketOffer via item_id as black_market_offers,
        has_many: RpgRecipe via result_item_id as recipes,
        has_many: RpgInventoryItem via item_id as inventory_entries,
        has_many: RpgItemInstance via item_id as instances,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "rpg_items_guildId_name_key",
        ],
        indexes: [
            (guild_id, kind) as "rpg_items_guildId_type_idx",
        ],
    },
}
