use runique::prelude::*;

model! {
    StaffServerRoleMapping,
    table: "staff_server_role_mappings",
    columns: camelCase,
    pk: id => Pk,
    {
        link_id: Pk [required, column: "staffServerLinkId"],

        // Le rôle staff (grade) côté source de la hiérarchie
        staff_role_id: Pk [nullable],

        // Le rôle Discord correspondant sur le serveur principal
        main_discord_role_id: text [nullable],

        // Le rôle Discord correspondant sur le serveur staff
        staff_discord_role_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffServerLink via link_id [cascade, cascade] as "staff_server_role_mappings_staffServerLinkId_fkey",
        belongs_to: StaffRole via staff_role_id [set_null, cascade] as "staff_server_role_mappings_staffRoleId_fkey",
    },
    meta: {
        unique_together: [
            (link_id, staff_role_id) as "staff_server_role_mappings_staffServerLinkId_staffRoleId_key",
        ],
        indexes: [
            (link_id) as "staff_server_role_mappings_staffServerLinkId_idx",
        ],
    },
}
