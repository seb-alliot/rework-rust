use runique::prelude::*;

model! {
    MentorReport,
    table: "mentor_reports",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        MentorReportType as "MentorReportType": [
            Positive = "POSITIVE",
            Negative = "NEGATIVE",
            Neutral = "NEUTRAL",
        ],
    },
    {
        period_id: Pk [required, column: "testingPeriodId"],
        author_id: Pk [required],

        // POSITIVE, NEGATIVE, NEUTRAL
        kind: choice [enum(MentorReportType), required, column: "type"],
        content: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: TestingPeriod via period_id [cascade, cascade] as "mentor_reports_testingPeriodId_fkey",
        belongs_to: StaffMember via author_id [cascade, cascade] as "mentor_reports_authorId_fkey",
    },
    meta: {
        indexes: [
            (period_id) as "mentor_reports_testingPeriodId_idx",
        ],
    },
}
