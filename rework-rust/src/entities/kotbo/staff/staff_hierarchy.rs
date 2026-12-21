use runique::prelude::*;

model! {
    StaffHierarchy,
    table: "staff_hierarchies",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // ex: "Modération", "Animation"
        name: text [required],
        description: text [nullable],
        // Couleur hex pour le schéma visuel
        color: text [nullable],
        // Emoji ou icône
        icon: text [nullable],
        sort_order: int [default: 0],
        // Hiérarchie supérieure (null = racine)
        parent_hierarchy_id: Pk [nullable],
        // Discord userId du responsable de cette hiérarchie
        responsable_user_id: text [nullable],
        // Rôle Discord du responsable (optionnel)
        discord_role_id: text [nullable],
        // Rôle Discord commun à tout le pôle : attribué automatiquement aux membres actifs
        // de cette hiérarchie pour simplifier la gestion des permissions Discord.
        pole_role_id: text [nullable],
        // Rôle Discord « séparateur » posé juste au-dessus des grades de la hiérarchie.
        // Avec separatorStyle : rôle créé et nommé par Kotbo. Sans : rôle existant choisi par l'admin (jamais renommé).
        separator_role_id: text [nullable],
        separator_style: text [nullable],
        // Faux : pôle hors staff (bénévoles, adhérents). Ses membres figurent dans
        // l'annuaire sans rôle staff, ni accès dashboard, ni immunité.
        is_staff: bool [default: true],
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_hierarchies_guildId_fkey",
        belongs_to: StaffHierarchy via parent_hierarchy_id [set_null, cascade] as "staff_hierarchies_parentHierarchyId_fkey",
        has_many: CustomForm via hierarchy_id as custom_forms,
        has_many: TestingPeriod via hierarchy_id as testing_periods,
        has_many: StaffServerLink via hierarchy_id as staff_server_links,
        has_many: StaffRole via hierarchy_id as roles,
        has_many: StaffHierarchy via parent_hierarchy_id as children_hierarchies,
        has_many: StaffMemberHierarchyGrade via hierarchy_id as member_grades,
        has_many: TutoringItem via hierarchy_id as tutoring_items,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "staff_hierarchies_guildId_name_key",
        ],
        indexes: [
            (guild_id, sort_order) as "staff_hierarchies_guildId_sortOrder_idx",
            (guild_id, parent_hierarchy_id) as "staff_hierarchies_guildId_parentHierarchyId_idx",
        ],
    },
}
