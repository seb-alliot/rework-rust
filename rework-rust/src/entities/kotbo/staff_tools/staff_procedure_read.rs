use runique::prelude::*;

model! {
    StaffProcedureRead,
    table: "staff_procedure_reads",
    pk: id => Pk,
    {
        procedure_id: Pk [required],
        staff_user_id: Pk [required],
        read_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: StaffProcedure via procedure_id [cascade],
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        unique_together: [(procedure_id, staff_user_id)],
    },
}
