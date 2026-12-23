//! `GET /wellbeing/network/cases`: the cases other servers of the network
//! entrust to the member. Both cells must share, and the member still be in
//! theirs: it is checked each time.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;

use super::{Cell, UNREADABLE, check_session};
use crate::{
    common::{format::iso_date, response::Failure, secret_box::open_wellbeing},
    discord::server,
    entities::{
        guild_network_member as network, wellbeing_case as case, wellbeing_config as config,
    },
    guild::access::InGuild,
};

/// The cells that share within the network of the server, its own included.
/// None outside a network.
pub async fn sharing_cells(db: &ADb, guild_id: &str) -> Result<Vec<config::Model>, DbErr> {
    let networks = network::Entity::find()
        .select_only()
        .column(network::Column::NetworkId)
        .filter(network::Column::GuildId.eq(guild_id))
        .into_query();
    let servers = network::Entity::find()
        .select_only()
        .column(network::Column::GuildId)
        .filter(network::Column::NetworkId.in_subquery(networks))
        .into_query();
    config::Entity::find()
        .filter(config::Column::GuildId.in_subquery(servers))
        .filter(config::Column::Enabled.eq(true))
        .filter(config::Column::NetworkPool.eq(true))
        .all(db)
        .await
}

type Row = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    NaiveDateTime,
    Option<String>,
);

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_session(&member)?;
    let cell = Cell::enter(db, member).await?;
    let (home, user_id) = (cell.guild_id(), cell.user_id());
    let shares = cell.is_in_team
        && cell
            .config
            .as_ref()
            .is_some_and(|config| config.network_pool);
    let mut cases = Vec::new();
    if shares {
        let cells = sharing_cells(db, home).await?;
        let others = cells
            .iter()
            .map(|config| config.guild_id.as_str())
            .filter(|id| *id != home);
        cases = entrusted(db, home, user_id, others.collect()).await?;
    }

    let mut shown: Vec<Value> = Vec::with_capacity(cases.len());
    for (id, guild_id, title, name, category, severity, status, updated_at, subject) in cases {
        // Never one about them.
        if subject.as_deref() == Some(user_id) {
            continue;
        }
        // Kept for a moment: a server is asked about once.
        let server = server::server(&guild_id).await?;
        // The bot left the server: its cell shares nothing more.
        let Some(server) = &*server else {
            continue;
        };
        let read =
            |text: &str| open_wellbeing(text, &guild_id).unwrap_or_else(|| UNREADABLE.to_owned());
        shown.push(json!({
            "id": id,
            "title": read(&title),
            "subjectName": read(&name),
            "category": category,
            "severity": severity,
            "status": status,
            "updatedAt": iso_date(&updated_at),
            "guildName": server.name,
            "guildId": guild_id,
        }));
    }
    Ok(Json(json!({ "cases": shown })).into_response())
}

/// The cases of the servers `others` that `user_id` follows from `home`.
async fn entrusted(
    db: &ADb,
    home: &str,
    user_id: &str,
    others: Vec<&str>,
) -> Result<Vec<Row>, DbErr> {
    if others.is_empty() {
        return Ok(Vec::new());
    }
    case::Entity::find()
        .select_only()
        .columns([
            case::Column::Id,
            case::Column::GuildId,
            case::Column::Title,
            case::Column::SubjectName,
            case::Column::Category,
            case::Column::Severity,
            case::Column::Status,
            case::Column::UpdatedAt,
            case::Column::SubjectUserId,
        ])
        .filter(case::Column::NetworkReferentId.eq(user_id))
        .filter(case::Column::NetworkReferentGuildId.eq(home))
        .filter(case::Column::GuildId.is_in(others))
        .filter(case::Column::DeletedAt.is_null())
        .order_by_desc(case::Column::UpdatedAt)
        .into_tuple()
        .all(db)
        .await
}
