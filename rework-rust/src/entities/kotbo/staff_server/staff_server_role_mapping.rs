use runique::prelude::*;

model! {
    StaffServerRoleMapping,
    table: "staff_server_role_mappings",
    pk: id => Pk,
    {
        link_id: Pk [required],

        // Le rôle staff (grade) côté source de la hiérarchie
        staff_role_id: Pk [nullable],

        // Le rôle Discord correspondant sur le serveur principal
        main_discord_role_id: text [nullable],

        // Le rôle Discord correspondant sur le serveur staff
        staff_discord_role_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffServerLink via link_id [cascade],
        belongs_to: StaffRole via staff_role_id [set_null],
    },
    meta: {
        unique_together: [(link_id, staff_role_id)],
        indexes: [(link_id)],
    },
}
