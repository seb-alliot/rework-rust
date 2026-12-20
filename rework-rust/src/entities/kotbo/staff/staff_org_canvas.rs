use runique::prelude::*;

// Canvas libre de l'organigramme : positions des cartes, cadres et traits. Purement visuel,
// sauf les traits « pleins liés » qui pilotent aussi StaffHierarchy.parentHierarchyId.
model! {
    StaffOrgCanvas,
    table: "staff_org_canvases",
    pk: id => Pk,
    {
        guild_id: text [required, unique],
        data: json [default: "{}"],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
}
