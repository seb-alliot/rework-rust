//! What this page reads.
use runique::{prelude::*, utils::aliases::ADb};

use crate::reading::periods::Range;
use entities_sanctions::{
    sanction::{self, SanctionType},
    sanction_report as report,
};

const MOST_SANCTIONS: u64 = 50_000;
const MOST_REPORTS: u64 = 20_000;

pub(super) type Given = (
    String,
    SanctionType,
    String,
    Option<String>,
    String,
    Option<String>,
    NaiveDateTime,
);

/// How many sanctions each member gave, or received.
type Counted = Vec<(String, i64)>;

/// The sanction a report is about, and when it happened.
pub(super) type Report = (String, NaiveDateTime);

/// The sanctions of the period, those of the period before counted by moderator
/// then by member, and the reports.
pub(super) async fn read_rows(
    db: &ADb,
    data_id: &str,
    range: &Range,
) -> Result<(Vec<Given>, Counted, Counted, Vec<Report>), DbErr> {
    let given = |(from, over): (NaiveDateTime, NaiveDateTime)| {
        search!(sanction::Entity =>
            GuildId eq data_id, CreatedAt gte from, CreatedAt lt over, ArchivedAt isnull)
        .into_select()
        .select_only()
    };
    let sanctions = given(range.instants())
        .columns([
            sanction::Column::Id,
            sanction::Column::Kind,
            sanction::Column::TargetUserId,
            sanction::Column::TargetTag,
            sanction::Column::ModeratorUserId,
            sanction::Column::ModeratorTag,
            sanction::Column::CreatedAt,
        ])
        .order_by_asc(sanction::Column::CreatedAt)
        .limit(MOST_SANCTIONS)
        .into_tuple::<Given>()
        .all(db);
    // Before, only how many each moderator gave and each member received.
    let counted_before = |by: sanction::Column| {
        given(range.previous_instants())
            .column(by)
            .column_as(sanction::Column::Id.count(), "given")
            .group_by(by)
            .into_tuple::<(String, i64)>()
            .all(db)
    };
    let (from, over) = range.instants();
    let reports = search!(report::Entity =>
        GuildId eq data_id, CreatedAt gte from, CreatedAt lt over, SanctionId not_null)
    .into_select()
    .select_only()
    .columns([report::Column::SanctionId, report::Column::IncidentAt])
    .limit(MOST_REPORTS)
    .into_tuple::<(String, NaiveDateTime)>()
    .all(db);
    tokio::try_join!(
        sanctions,
        counted_before(sanction::Column::ModeratorUserId),
        counted_before(sanction::Column::TargetUserId),
        reports,
    )
}
