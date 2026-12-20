use runique::prelude::*;

// Batiment du village d'une guilde.
//
// Le catalogue est statique (`rpgGuildBuildings.ts`) : seul le niveau atteint vit en
// base. `buildingId` refere donc le catalogue sans cle etrangere - un batiment retire
// d'une version a l'autre laisse une ligne inerte, que la lecture ignore, plutot qu'une
// contrainte qui ferait echouer la migration de tout un serveur.
model! {
    RpgGuildBuilding,
    table: "rpg_guild_buildings",
    pk: id => Pk,
    {
        rpg_guild_id: Pk [required],
        building_id: text [required],
        // Niveau construit, de 1 a `maxLevel`. Une ligne absente vaut « pas encore batie ».
        level: int [default: 1],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: RpgGuild via rpg_guild_id [cascade],
    },
    meta: {
        unique_together: [(rpg_guild_id, building_id)],
        indexes: [(rpg_guild_id)],
    },
}
