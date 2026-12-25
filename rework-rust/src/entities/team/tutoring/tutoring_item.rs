use runique::prelude::*;

model! {
    TutoringItem,
    table: "tutoring_items",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // e.g., "Outils", "Savoir", "Accès"
        category: text [required],
        title: text [required],
        description: text [nullable],
        sort_order: int [default: 0],

        // null = item commun à toutes les hiérarchies
        hierarchy_id: Pk [nullable],
        // null = item commun à tous les grades de la hiérarchie ciblée
        grade: text [nullable],
        // Rôles Discord attribués à la validation
        grant_role_ids: array(text) [nullable, default: []],
        // Section dashboard débloquée à la validation
        grant_dashboard_section: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "tutoring_items_guildId_fkey",
        belongs_to: StaffHierarchy via hierarchy_id [cascade, cascade] as "tutoring_items_hierarchyId_fkey",
        has_many: TutoringChecklistProgress via item_id as progress,
    },
    meta: {
        indexes: [
            (guild_id, sort_order) as "tutoring_items_guildId_sortOrder_idx",
            (guild_id, hierarchy_id, grade) as "tutoring_items_guildId_hierarchyId_grade_idx",
        ],
    },
}
