use runique::prelude::*;

// Canvas libre de l'organigramme : positions des cartes, cadres et traits. Purement visuel,
// sauf les traits « pleins liés » qui pilotent aussi StaffHierarchy.parentHierarchyId.
model! {
    StaffOrgCanvas,
    table: "staff_org_canvases",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        data: json_binary [default: "{}"],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_org_canvases_guildId_fkey",
    },
}
