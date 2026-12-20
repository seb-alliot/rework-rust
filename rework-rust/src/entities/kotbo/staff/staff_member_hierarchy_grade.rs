use runique::prelude::*;

model! {
    StaffMemberHierarchyGrade,
    table: "staff_hierarchy_grades",
    pk: id => Pk,
    {
        staff_member_id: Pk [required],
        hierarchy_id: Pk [required],
        // Nom du grade dans cette hiérarchie
        grade: text [required],
        joined_at: timestamp_tz [auto_now],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_member_id [cascade],
        belongs_to: StaffHierarchy via hierarchy_id [cascade],
    },
    meta: {
        unique_together: [(staff_member_id, hierarchy_id)],
        indexes: [(hierarchy_id)],
    },
}
