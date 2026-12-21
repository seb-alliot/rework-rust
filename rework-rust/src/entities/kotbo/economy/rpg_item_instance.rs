use runique::prelude::*;

// Exemplaire individualisé d'un objet possédé : un exemplaire forgé ou enchanté, distinct
// des exemplaires ordinaires de la même pile.
//
// `RpgInventoryItem.quantity` compte TOUS les exemplaires ; chaque ligne d'ici en désigne
// un seul, et il y en a au plus autant que la quantité. Les exemplaires ordinaires sont la
// différence. Une épée forgée à +2 ne rend donc plus +2 les épées ramassées ensuite.
//
// Un exemplaire revenu à +0 sans enchantement est supprimé : il redevient ordinaire et
// rejoint la pile. `equipped` désigne l'exemplaire porté quand l'objet occupe un
// emplacement ; sans exemplaire marqué, c'est un exemplaire ordinaire qui est porté.
model! {
    RpgItemInstance,
    table: "rpg_item_instances",
    columns: camelCase,
    pk: id => Pk,
    {
        rpg_profile_id: Pk [required],
        item_id: Pk [required],

        // Niveau d'amélioration (forge), de 0 à 10.
        upgrade: int [default: 0],
        // Enchantements posés : [{ id: string, tier: number }]. Validé par `parseEnchants`.
        enchants: json_binary [default: "[]"],
        // Exemplaire porté. Au plus un par (profil, objet), un objet n'occupant qu'un emplacement.
        equipped: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: RpgProfile via rpg_profile_id [cascade, cascade] as "rpg_item_instances_rpgProfileId_fkey",
        belongs_to: RpgItem via item_id [cascade, cascade] as "rpg_item_instances_itemId_fkey",
    },
    meta: {
        indexes: [
            (rpg_profile_id, item_id) as "rpg_item_instances_rpgProfileId_itemId_idx",
        ],
    },
}
