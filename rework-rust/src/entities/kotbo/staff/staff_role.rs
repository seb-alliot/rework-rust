use runique::prelude::*;

model! {
    StaffRole,
    table: "staff_roles",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        // 0 = Helper, 1 = Mod, etc.
        level: int [default: 0],
        discord_role_id: text [nullable],
        // Couleur optionnelle
        color: text [nullable],
        sort_order: int [default: 0],
        enabled: bool [default: true],
        // null = hiérarchie par défaut (rétrocompat)
        hierarchy_id: Pk [nullable],
        // Ce rôle est au sommet de sa hiérarchie
        is_responsable: bool [default: false],
        // Habilitation que ce grade donne à qui le porte, dans sa hiérarchie (informatif).
        clearance_level_id: Pk [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffClearanceLevel via clearance_level_id [set_null],
        belongs_to: Guild via guild_id [cascade],
        belongs_to: StaffHierarchy via hierarchy_id [set_null],
        has_many: StaffServerRoleMapping via staff_role_id as server_role_mappings,
    },
    meta: {
        unique_together: [(guild_id, name)],
        indexes: [
            (guild_id, level),
            (guild_id, hierarchy_id),
        ],
    },
}
