//! Who may read the statistics, and what the free plan leaves out.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use crate::reading::periods;
use base_database::db::read_column;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::{rights::Rights, sections::Sections},
    modules::plan::{FREE, opened_plan},
};

/// The module, and its section.
pub(super) const ANALYTICS: &str = "analytics";

/// The member's rights on the statistics. Refuses a server where they are
/// off, and a member whose role hides the section.
pub async fn enter(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    let rights = Sections::of(db, member, ANALYTICS).await?.rights(ANALYTICS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(rights)
    } else {
        let why = t("api.analytics_access_required");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// Whether the server is on the free plan, which reads the views and the
/// notes without writing them. A server the database doesn't know is.
pub(super) async fn is_on_free_plan(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let plan: Option<String> =
        read_column::<guild::Entity, _>(db, guild::Column::Plan, (guild::Column::Id, guild_id))
            .await?;
    Ok(plan.is_none_or(|plan| opened_plan(&plan) == FREE))
}

/// The page offers the paid plan when it reads `plan_required`.
pub(super) fn paid_plan_only() -> Failure {
    Failure::Refused(
        StatusCode::PAYMENT_REQUIRED,
        json!({ "error": "plan_required", "message": t("api.analytics_paid_plan_only") }),
    )
}

/// The rights of the member and whether the server is on the free plan, read
/// together. The rights are to be looked at first: a refusal goes before all.
async fn entered_and_plan(
    db: &ADb,
    member: &InGuild,
) -> (Result<Rights, Failure>, Result<bool, DbErr>) {
    tokio::join!(enter(db, member), is_on_free_plan(db, &member.guild_id))
}

/// What the address of a reading asks, by name.
pub(super) type Asked = HashMap<String, String>;

/// The days the free plan reads back.
const FREE_DAYS: i64 = 7;

/// What narrows a reading: the free plan reads the whole server only.
const PAID_FILTERS: [&str; 8] = [
    "startDate",
    "endDate",
    "channel",
    "role",
    "excludeStaff",
    "channelType",
    "tag",
    "tenure",
];

/// Entry for a reading the free plan has too: there, the period is brought
/// back to `FREE_DAYS` and the filters are dropped, in `asked` itself.
pub(super) async fn enter_to_read(
    db: &ADb,
    member: &InGuild,
    asked: &mut Asked,
) -> Result<(), Failure> {
    let (entered, is_free) = entered_and_plan(db, member).await;
    entered?;
    if is_free? {
        // The routes read `period` or `days`: both are bounded.
        for name in ["period", "days"] {
            let days = asked
                .get(name)
                .and_then(|sent| periods::leading_whole_number(sent))
                .filter(|days| *days > 0)
                .map_or(FREE_DAYS, |days| days.min(FREE_DAYS));
            asked.insert(name.to_string(), days.to_string());
        }
        for name in PAID_FILTERS {
            asked.remove(name);
        }
    }
    Ok(())
}

/// Entry for an analysis only the paid plans have.
pub(super) async fn enter_paid_analysis(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter_to_write(db, member).await.map(|_| ())
}

/// Refuses a write on a server of the free plan.
pub(super) async fn enter_to_write(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    let (entered, is_free) = entered_and_plan(db, member).await;
    let rights = entered?;
    if is_free? {
        return Err(paid_plan_only());
    }
    Ok(rights)
}

/// Entry for what only those who set the statistics up may write: alerts and
/// reports. Rights come before the plan, as in the bot.
pub(super) async fn enter_to_configure(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let (entered, is_free) = entered_and_plan(db, member).await;
    let rights = entered?;
    if !member.access.can_manage_settings() && !rights.can_configure {
        let why = t("api.admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if is_free? {
        return Err(paid_plan_only());
    }
    Ok(())
}
