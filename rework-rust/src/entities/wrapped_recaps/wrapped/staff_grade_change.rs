use runique::prelude::*;

// Promotions, rétrogradations, entrées et départs : la fiche staff ne garde que le grade courant.
model! {
    StaffGradeChange,
    table: "staff_grade_changes",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // null = grade global
        hierarchy_id: text [nullable],
        // null = entrée
        from_grade: text [nullable],
        // null = départ
        to_grade: text [nullable],
        // YYYY-MM-DD
        date_key: text [required],
        changed_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_grade_changes_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id) as "staff_grade_changes_guildId_userId_idx",
            (user_id) as "staff_grade_changes_userId_idx",
            (date_key) as "staff_grade_changes_dateKey_idx",
        ],
    },
}
