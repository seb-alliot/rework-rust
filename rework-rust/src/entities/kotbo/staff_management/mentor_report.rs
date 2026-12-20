use runique::prelude::*;

model! {
    MentorReport,
    table: "mentor_reports",
    pk: id => Pk,
    enums: {
        MentorReportType: [
            Positive = "POSITIVE",
            Negative = "NEGATIVE",
            Neutral = "NEUTRAL",
        ],
    },
    {
        period_id: Pk [required],
        author_id: Pk [required],

        // POSITIVE, NEGATIVE, NEUTRAL
        kind: choice [enum(MentorReportType), required],
        content: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: TestingPeriod via period_id [cascade],
        belongs_to: StaffMember via author_id [cascade],
    },
    meta: {
        indexes: [(period_id)],
    },
}
