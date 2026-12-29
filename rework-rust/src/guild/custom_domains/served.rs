//! The domains served, read again every minute as the bot does: a request can't wait
//! for the database to know whose domain it came by.
use std::time::Duration;

use runique::{
    prelude::*,
    sea_orm::{JoinType, RelationDef},
    utils::aliases::ADb,
};

use base_web::custom_domain::{self, Domain};
use entities_servers::{guild, white_label_instance as instance};
use entities_settings::custom_bot_config::{Column, Entity};
use entities_team::staff_server_link;
use guild_core::modules::plan::{FREE, plan_named};

const BETWEEN_READS: Duration = Duration::from_secs(60);

/// The plan, the domain, its server, its Discord application's identifier and secret,
/// its bot's name and picture, whether the dashboard opens there only, then whether its
/// instance is on and on which port.
type Row = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    bool,
    Option<bool>,
    Option<i32>,
);

/// Reads the domains, then again and again while this server runs.
pub async fn keep_read(db: ADb) {
    refresh(&db).await;
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(BETWEEN_READS).await;
            refresh(&db).await;
        }
    });
}

/// The domains served now; as last read when the database can't be: Traefik would drop
/// those missing from an answer.
pub async fn refresh(db: &ADb) -> Vec<Arc<Domain>> {
    match read(db).await {
        Ok(domains) => custom_domain::remember(domains),
        Err(error) => {
            tracing::warn!(%error, "domaines perso illisibles : dernière liste connue");
        }
    }
    custom_domain::served()
}

/// The domains checked, with their own Discord application, of a server whose plan
/// opens them.
async fn read(db: &ADb) -> Result<Vec<Arc<Domain>>, DbErr> {
    let to_server: RelationDef = Entity::belongs_to(guild::Entity)
        .from(Column::GuildId)
        .to(guild::Column::Id)
        .into();
    let to_instance: RelationDef = guild::Entity::belongs_to(instance::Entity)
        .from(guild::Column::InstanceId)
        .to(instance::Column::Id)
        .into();
    let mut rows: Vec<Row> = search!(Entity =>
        CustomDashboardUrl not_null,
        CustomDomainVerifiedAt not_null,
        BotClientId not_null,
        BotClientSecret not_null)
    .into_select()
    .select_only()
    .column(guild::Column::Plan)
    .columns([
        Column::CustomDashboardUrl,
        Column::GuildId,
        Column::BotClientId,
        Column::BotClientSecret,
        Column::BotName,
        Column::BotAvatarUrl,
        Column::CustomDomainOnly,
    ])
    .columns([instance::Column::Enabled, instance::Column::ApiPort])
    .join(JoinType::InnerJoin, to_server)
    .join(JoinType::LeftJoin, to_instance)
    .into_tuple()
    .all(db)
    .await?;
    rows.retain(|(plan, ..)| plan_named(plan) != FREE);
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let ids: Vec<&str> = rows.iter().map(|(_, _, id, ..)| id.as_str()).collect();
    let links: Vec<(String, String)> =
        search!(staff_server_link::Entity => Enabled eq true, MainGuildId in (ids))
            .into_select()
            .select_only()
            .columns([
                staff_server_link::Column::MainGuildId,
                staff_server_link::Column::StaffGuildId,
            ])
            .into_tuple()
            .all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|row| Arc::new(domain_of(row, &links)))
        .collect())
}

fn domain_of(row: Row, links: &[(String, String)]) -> Domain {
    let (_, host, guild_id, client_id, secret, bot_name, bot_avatar_url, is_only, is_on, port) =
        row;
    let staff = links
        .iter()
        .filter(|(main, _)| *main == guild_id)
        .map(|(_, staff)| staff.clone());
    Domain {
        host,
        api_port: port.filter(|port| is_on == Some(true) && *port != 0),
        guild_ids: std::iter::once(guild_id.clone()).chain(staff).collect(),
        guild_id,
        client_id,
        sealed_client_secret: secret,
        bot_name,
        bot_avatar_url,
        is_exclusive: is_only,
    }
}
