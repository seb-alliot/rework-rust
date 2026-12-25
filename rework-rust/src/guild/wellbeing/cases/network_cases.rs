//! `GET /wellbeing/network/cases` and `…/{case_id}`: the cases other servers
//! of the network entrust to the member. Both cells must share, and the member
//! still be in theirs: it is checked each time.
use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{QueryTrait, TransactionTrait};
use sea_query::SelectStatement;

use super::case_record::{add_events, context, open_fields};
use crate::{Cell, JOURNAL, UNREADABLE, check_session, refused};
use base::{
    common::{
        database::{db::now, whole_row::whole_row},
        security::secret_box::open_wellbeing,
        web::response::Failure,
        writing::format::iso_date,
    },
    discord::server_content::server,
};
use entities_support::{
    guild_network_member as network, wellbeing_case as case, wellbeing_case_event as event,
    wellbeing_case_note as note, wellbeing_config as config,
};
use guild_core::{access::InGuild, journal};

/// What the history of a case says of a reading, and of one from the network.
const VIEWED: &str = "VIEWED";
const FROM_NETWORK: &str = "NETWORK";
/// Someone who opens a case again within this many minutes isn't written twice.
const SAME_VIEW: i64 = 15;

/// The servers of the network of `guild_id`, itself included; none outside a
/// network.
pub fn servers_around(guild_id: &str) -> SelectStatement {
    let networks = network::Entity::find()
        .select_only()
        .column(network::Column::NetworkId)
        .filter(network::Column::GuildId.eq(guild_id))
        .into_query();
    network::Entity::find()
        .select_only()
        .column(network::Column::GuildId)
        .filter(network::Column::NetworkId.in_subquery(networks))
        .into_query()
}

/// The cells that share within the network of the server, its own included.
/// None outside a network.
pub async fn sharing_cells(db: &ADb, guild_id: &str) -> Result<Vec<config::Model>, DbErr> {
    config::Entity::find()
        .filter(config::Column::GuildId.in_subquery(servers_around(guild_id)))
        .filter(config::Column::Enabled.eq(true))
        .filter(config::Column::NetworkPool.eq(true))
        .all(db)
        .await
}

/// The other servers whose cell shares with this one; none for who isn't in the
/// team, nor when this cell doesn't share.
async fn sharing_with(db: &ADb, cell: &Cell) -> Result<Vec<String>, DbErr> {
    let shares = cell.is_in_team
        && cell
            .config
            .as_ref()
            .is_some_and(|config| config.network_pool);
    if !shares {
        return Ok(Vec::new());
    }
    let cells = sharing_cells(db, cell.guild_id()).await?;
    Ok(cells
        .into_iter()
        .map(|config| config.guild_id)
        .filter(|id| id != cell.guild_id())
        .collect())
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
    let others = sharing_with(db, &cell).await?;
    let cases = entrusted(db, home, user_id, &others).await?;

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
    others: &[String],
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
        .filter(case::Column::GuildId.is_in(others.iter().map(String::as_str)))
        .filter(case::Column::DeletedAt.is_null())
        .order_by_desc(case::Column::UpdatedAt)
        .into_tuple()
        .all(db)
        .await
}

#[derive(Deserialize)]
pub struct CaseInPath {
    case_id: String,
}

/// `GET /wellbeing/network/cases/{case_id}`: what the referent reads and writes
/// about. The plan, the documents and the exchange with who reported it stay
/// with the cell of the case.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_session(&member)?;
    let cell = Cell::enter(db, member).await?;
    let not_shared = || refused(StatusCode::NOT_FOUND, "api.wellbeing_case_not_shared");
    let others = sharing_with(db, &cell).await?;
    if others.is_empty() {
        return Err(not_shared());
    }
    let case = case::Entity::find_by_id(case_id.as_str())
        .filter(case::Column::NetworkReferentId.eq(cell.user_id()))
        .filter(case::Column::NetworkReferentGuildId.eq(cell.guild_id()))
        .filter(case::Column::GuildId.is_in(others))
        .filter(case::Column::DeletedAt.is_null())
        .one(db)
        .await?
        // Never one about them.
        .filter(|case| case.subject_user_id.as_deref() != Some(cell.user_id()))
        .ok_or_else(not_shared)?;
    let server = server::server(&case.guild_id).await?;
    // The bot left the server: its cell shares nothing more.
    let Some(server) = &*server else {
        return Err(not_shared());
    };

    if viewed(db, &cell, &case_id).await? {
        // The journal of the server of the case says who read it, and from where.
        let home = server::server(cell.guild_id()).await?;
        let home = (*home).as_ref().map_or_else(
            || format!("Serveur {}", cell.guild_id()),
            |home| home.name.clone(),
        );
        let details =
            format!("Référent du réseau : dossier {case_id} ouvert depuis la cellule de {home}.");
        let entry = journal::Entry {
            module: JOURNAL,
            action: "Consultation Cellule de suivi",
            details: &details,
            kind: "Sécurité",
            channel_id: None,
        };
        let context = server.name.clone();
        journal::note_in(db, &cell.member, &case.guild_id, entry, context).await;
    }

    let notes = note::Entity::find()
        .filter(note::Column::CaseId.eq(case_id.as_str()))
        .order_by_asc(note::Column::CreatedAt)
        .all(db)
        .await?;
    let of_case = context(&case_id);
    let notes: Vec<Value> = notes
        .iter()
        .map(|note| {
            let mut shown = whole_row(note);
            open_fields(&mut shown, &["content", "originalContent"], &of_case);
            shown
        })
        .collect();
    let mut item = whole_row(&case);
    open_fields(
        &mut item,
        &["title", "subjectName", "summary"],
        &case.guild_id,
    );
    Ok(Json(json!({
        "item": {
            "id": case.id,
            "guildName": server.name,
            "title": item["title"],
            "subjectName": item["subjectName"],
            "summary": item["summary"],
            "category": case.category,
            "severity": case.severity,
            "status": case.status,
            "updatedAt": iso_date(&case.updated_at),
            "notes": notes,
        },
    }))
    .into_response())
}

/// Writes in the history of the case that the member opened it, unless they
/// just did. Whether it was written.
async fn viewed(db: &ADb, cell: &Cell, case_id: &str) -> Result<bool, DbErr> {
    let transaction = db.begin().await?;
    // Locked: two readings at once would both be written, from the same line.
    case::Entity::find_by_id(case_id)
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let lately = event::Entity::find()
        .filter(event::Column::CaseId.eq(case_id))
        .filter(event::Column::Kind.eq(VIEWED))
        .filter(event::Column::ActorId.eq(cell.user_id()))
        .filter(event::Column::CreatedAt.gt(now() - TimeDelta::minutes(SAME_VIEW)))
        .count(&transaction)
        .await?;
    if lately > 0 {
        return Ok(false);
    }
    add_events(&transaction, cell, case_id, &[(VIEWED, Some(FROM_NETWORK))]).await?;
    transaction.commit().await?;
    Ok(true)
}
