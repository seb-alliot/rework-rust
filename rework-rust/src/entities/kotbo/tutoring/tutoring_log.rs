use runique::prelude::*;

model! {
    TutoringLog,
    table: "tutoring_logs",
    pk: id => Pk,
    {
        period_id: Pk [required],
        content: text [required],
        date: timestamp_tz [auto_now],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: TestingPeriod via period_id [cascade],
    },
    meta: {
        indexes: [(period_id, date)],
    },
}
