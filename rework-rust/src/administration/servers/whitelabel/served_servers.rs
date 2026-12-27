//! The servers of the instances: how many, their plans and the state of their own bots.
use runique::{prelude::*, utils::aliases::ADb};

use entities_servers::guild;
use entities_settings::custom_bot_config as custom;

/// How many servers each instance serves.
pub(super) async fn servers_by_instance(db: &ADb) -> Result<HashMap<String, i64>, DbErr> {
    let counts = guild::Entity::find()
        .select_only()
        .column(guild::Column::InstanceId)
        .column_as(guild::Column::Id.count(), "servers")
        .filter(guild::Column::InstanceId.is_not_null())
        .group_by(guild::Column::InstanceId)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}

/// The plan of each server, and the instance that serves it.
pub(super) type Plans = HashMap<String, (String, Option<String>)>;

pub(super) async fn plans_of(db: &ADb, servers: &HashSet<&str>) -> Result<Plans, DbErr> {
    let plans = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::Id,
            guild::Column::Plan,
            guild::Column::InstanceId,
        ])
        .filter(guild::Column::Id.is_in(servers.iter().copied()))
        .into_tuple::<(String, String, Option<String>)>()
        .all(db)
        .await?;
    let plans = plans.into_iter();
    Ok(plans.map(|(id, plan, by)| (id, (plan, by))).collect())
}

/// A server's own bot: whether it runs, its last error, its address and when
/// that was checked.
pub(super) type State = (bool, Option<String>, Option<String>, Option<NaiveDateTime>);

pub(super) async fn states_of(
    db: &ADb,
    servers: &HashSet<&str>,
) -> Result<HashMap<String, State>, DbErr> {
    type Row = (
        String,
        bool,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    let states: Vec<Row> = custom::Entity::find()
        .select_only()
        .columns([
            custom::Column::GuildId,
            custom::Column::IsRunning,
            custom::Column::LastError,
            custom::Column::CustomDashboardUrl,
            custom::Column::CustomDomainVerifiedAt,
        ])
        .filter(custom::Column::GuildId.is_in(servers.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;
    let states = states.into_iter();
    Ok(states
        .map(|(id, is_running, error, domain, verified_at)| {
            (id, (is_running, error, domain, verified_at))
        })
        .collect())
}
