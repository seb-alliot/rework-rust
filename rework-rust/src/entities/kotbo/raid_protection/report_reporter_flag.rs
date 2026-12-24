use runique::prelude::*;

// Reporter flagged or blocked after too many refused reports.
model! {
    ReportReporterFlag,
    table: "report_reporter_flags",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        blocked: bool [default: false],
        refused: int [default: 0],
        flagged_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "report_reporter_flags_guildId_fkey",
    },
}
