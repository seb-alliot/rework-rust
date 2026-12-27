//! `GET /wellbeing/network/cases` and `…/{case_id}`: the cases other servers
//! of the network entrust to the member. Both cells must share, and the member
//! still be in theirs: it is checked each time.
use chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{QueryTrait, TransactionTrait};
use sea_query::SelectStatement;

use super::{
    case_record::{add_events, context},
    shown_case::{ShownNote, opened},
};
use crate::{Cell, JOURNAL, check_session, readable_text, refused};
use base_database::db::now;
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::IsoDate;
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
    sharing(guild_id).all(db).await
}

fn sharing(guild_id: &str) -> Select<config::Entity> {
    config::Entity::find()
        .filter(config::Column::GuildId.in_subquery(servers_around(guild_id)))
        .filter(config::Column::Enabled.eq(true))
        .filter(config::Column::NetworkPool.eq(true))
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
    sharing(cell.guild_id())
        .select_only()
        .column(config::Column::GuildId)
        .filter(config::Column::GuildId.ne(cell.guild_id()))
        .into_tuple()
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
    let others = sharing_with(db, &cell).await?;
    let cases = entrusted(db, home, user_id, &others).await?;

    let mut shown = Vec::with_capacity(cases.len());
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
        shown.push(EntrustedCase {
            id,
            title: readable_text(&title, &guild_id),
            subject_name: readable_text(&name, &guild_id),
            category,
            severity,
            status,
            updated_at: IsoDate(updated_at),
            guild_name: server.name.clone(),
            guild_id,
        });
    }
    Ok(Json(EntrustedAnswer { cases: shown }).into_response())
}

#[derive(Serialize)]
struct EntrustedAnswer {
    cases: Vec<EntrustedCase>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EntrustedCase {
    id: String,
    title: String,
    subject_name: String,
    category: String,
    severity: String,
    status: String,
    updated_at: IsoDate,
    guild_name: String,
    guild_id: String,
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
    let (of_server, of_case) = (case.guild_id.as_str(), context(&case_id));
    let item = SharedCase {
        id: &case.id,
        guild_name: &server.name,
        title: opened(&case.title, of_server),
        subject_name: opened(&case.subject_name, of_server),
        summary: opened(&case.summary, of_server),
        category: &case.category,
        severity: &case.severity,
        status: &case.status,
        updated_at: IsoDate(case.updated_at),
        notes: notes
            .iter()
            .map(|note| ShownNote::of(note, &of_case))
            .collect(),
    };
    Ok(Json(SharedCaseAnswer { item }).into_response())
}

#[derive(Serialize)]
struct SharedCaseAnswer<'a> {
    item: SharedCase<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SharedCase<'a> {
    id: &'a str,
    guild_name: &'a str,
    title: String,
    subject_name: String,
    summary: String,
    category: &'a str,
    severity: &'a str,
    status: &'a str,
    updated_at: IsoDate,
    notes: Vec<ShownNote<'a>>,
}

/// Writes in the history of the case that the member opened it, unless they
/// just did. Whether it was written.
async fn viewed(db: &ADb, cell: &Cell, case_id: &str) -> Result<bool, DbErr> {
    let transaction = db.begin().await?;
    // Locked: two readings at once would both be written, from the same line.
    case::Entity::find_by_id(case_id)
        .select_only()
        .column(case::Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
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
