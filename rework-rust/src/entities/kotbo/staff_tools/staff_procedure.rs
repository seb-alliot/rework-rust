use runique::prelude::*;

model! {
    StaffProcedure,
    table: "staff_procedures",
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        content: text [required],
        sort_order: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: StaffProcedureRead via procedure_id as reads,
    },
    meta: {
        indexes: [(guild_id, sort_order)],
    },
}
