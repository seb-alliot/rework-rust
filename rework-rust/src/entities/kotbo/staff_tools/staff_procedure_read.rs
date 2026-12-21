use runique::prelude::*;

model! {
    StaffProcedureRead,
    table: "staff_procedure_reads",
    columns: camelCase,
    pk: id => Pk,
    {
        procedure_id: Pk [required],
        staff_user_id: Pk [required],
        read_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: StaffProcedure via procedure_id [cascade, cascade] as "staff_procedure_reads_procedureId_fkey",
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_procedure_reads_staffUserId_fkey",
    },
    meta: {
        unique_together: [
            (procedure_id, staff_user_id) as "staff_procedure_reads_procedureId_staffUserId_key",
        ],
    },
}
