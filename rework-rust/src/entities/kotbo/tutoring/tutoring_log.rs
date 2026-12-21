use runique::prelude::*;

model! {
    TutoringLog,
    table: "tutoring_logs",
    columns: camelCase,
    pk: id => Pk,
    {
        period_id: Pk [required, column: "testingPeriodId"],
        content: text [required],
        date: timestamp [auto_now],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: TestingPeriod via period_id [cascade, cascade] as "tutoring_logs_testingPeriodId_fkey",
    },
    meta: {
        indexes: [
            (period_id, date) as "tutoring_logs_testingPeriodId_date_idx",
        ],
    },
}
