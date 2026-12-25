use runique::prelude::*;

model! {
    StaffProcedure,
    table: "staff_procedures",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        content: text [required],
        sort_order: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_procedures_guildId_fkey",
        has_many: StaffProcedureRead via procedure_id as reads,
    },
    meta: {
        indexes: [
            (guild_id, sort_order) as "staff_procedures_guildId_sortOrder_idx",
        ],
    },
}
