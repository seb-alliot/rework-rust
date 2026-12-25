use runique::prelude::*;

model! {
    StaffMemberHierarchyGrade,
    table: "staff_member_hierarchy_grades",
    columns: camelCase,
    pk: id => Pk,
    {
        staff_member_id: Pk [required],
        hierarchy_id: Pk [required],
        // Nom du grade dans cette hiérarchie
        grade: text [required],
        joined_at: timestamp [auto_now],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_member_id [cascade, cascade] as "staff_member_hierarchy_grades_staffMemberId_fkey",
        belongs_to: StaffHierarchy via hierarchy_id [cascade, cascade] as "staff_member_hierarchy_grades_hierarchyId_fkey",
    },
    meta: {
        unique_together: [
            (staff_member_id, hierarchy_id) as "staff_member_hierarchy_grades_staffMemberId_hierarchyId_key",
        ],
        indexes: [
            (hierarchy_id) as "staff_member_hierarchy_grades_hierarchyId_idx",
        ],
    },
}
