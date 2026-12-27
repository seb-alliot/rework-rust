//! What waits for the staff.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use entities_protection::{dc_detection_sample as sample, member_report as report};
use entities_sanctions::sanction;

/// The reason written for a sanction given without any.
const NO_REASON: &str = "Aucune raison fournie";

/// What waits for the staff; `None` for what couldn't be read.
pub struct Waiting {
    /// All the sanctions, and those without a reason.
    pub sanctions: Option<(u64, u64)>,
    /// The double accounts to decide on.
    pub double_accounts: Option<u64>,
    pub reports: Option<u64>,
}

pub(super) async fn waiting(db: &ADb, data_id: &str) -> Waiting {
    let without_reason = Condition::all().add(sanction::Column::Reason.is_in(["", NO_REASON]));
    let sanctions = sanction::Entity::find()
        .select_only()
        .column_as(sanction::Column::Id.count(), "sanctions")
        .expr_as(
            Func::count(Expr::col(Asterisk)).filter(without_reason),
            "without_reason",
        )
        .filter(sanction::Column::GuildId.eq(data_id))
        .into_tuple::<(i64, i64)>()
        .one(db);
    let (sanctions, double_accounts, reports) = tokio::join!(
        sanctions,
        sample::Entity::find()
            .filter(sample::Column::GuildId.eq(data_id))
            .filter(sample::Column::Label.is_null())
            .count(db),
        report::Entity::find()
            .filter(report::Column::GuildId.eq(data_id))
            .filter(report::Column::Status.eq("PENDING"))
            .count(db),
    );
    Waiting {
        sanctions: sanctions.ok().map(|counted| {
            let (all, without_reason) = counted.unwrap_or_default();
            (all.unsigned_abs(), without_reason.unsigned_abs())
        }),
        double_accounts: double_accounts.ok(),
        reports: reports.ok(),
    }
}
