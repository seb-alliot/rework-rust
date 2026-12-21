use runique::prelude::*;

model! {
    StaffRole,
    table: "staff_roles",
    columns: camelCase,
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

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffClearanceLevel via clearance_level_id [set_null, cascade] as "staff_roles_clearanceLevelId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_roles_guildId_fkey",
        belongs_to: StaffHierarchy via hierarchy_id [set_null, cascade] as "staff_roles_hierarchyId_fkey",
        has_many: StaffServerRoleMapping via staff_role_id as server_role_mappings,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "staff_roles_guildId_name_key",
        ],
        indexes: [
            (guild_id, level) as "staff_roles_guildId_level_idx",
            (guild_id, hierarchy_id) as "staff_roles_guildId_hierarchyId_idx",
        ],
    },
}
