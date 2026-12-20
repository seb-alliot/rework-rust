use runique::prelude::*;

model! {
    TutoringItem,
    table: "tutoring_items",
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
        grant_role_ids: json [default: "[]"],
        // Section dashboard débloquée à la validation
        grant_dashboard_section: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: StaffHierarchy via hierarchy_id [cascade],
        has_many: TutoringChecklistProgress via item_id as progress,
    },
    meta: {
        indexes: [
            (guild_id, sort_order),
            (guild_id, hierarchy_id, grade),
        ],
    },
}
