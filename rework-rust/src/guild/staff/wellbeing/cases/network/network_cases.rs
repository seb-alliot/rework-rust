//! `GET /wellbeing/network/cases` and `…/{case_id}`: the cases other servers
//! of the network entrust to the member. Both cells must share, and the member
//! still be in theirs: it is checked each time.
use runique::{prelude::*, sea_orm::QueryTrait};
use sea_query::SelectStatement;

use crate::{
    Cell, JOURNAL, alerts,
    cases::{
        CaseInPath,
        case_record::context,
        reading::{
            openings::viewed,
            shown_case::{ShownNote, opened},
        },
    },
    check_session, readable_text,
};
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::{
    guild_network_member as network, wellbeing_case as case, wellbeing_case_note as note,
    wellbeing_config as config,
};
use guild_core::{access::InGuild, journal};

/// What the history of a case says of a reading, or of a note, from the network.
pub(in crate::cases) const FROM_NETWORK: &str = "NETWORK";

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
    search!(case::Entity =>
        NetworkReferentId eq user_id, NetworkReferentGuildId eq home, GuildId in (others),
        DeletedAt isnull, desc UpdatedAt)
    .into_select()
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
    .into_tuple()
    .all(db)
    .await
}

/// The case `case_id` entrusted to the member, and the name of its server. Every condition is
/// checked again: a cell that stops sharing closes it at once.
// Bot: wellbeingNetwork.ts, `networkReferentCaseRefs`.
pub(in crate::cases) async fn entrusted_case(
    db: &ADb,
    cell: &Cell,
    case_id: &str,
) -> Result<(case::Model, String), Failure> {
    let not_shared = || Failure::unknown("api.wellbeing_case_not_shared");
    let others = sharing_with(db, cell).await?;
    if others.is_empty() {
        return Err(not_shared());
    }
    let case = search!(case::Entity =>
        Id eq case_id, NetworkReferentId eq cell.user_id(),
        NetworkReferentGuildId eq cell.guild_id(), GuildId in (others), DeletedAt isnull)
    .first(db)
    .await?
    // Never one about them.
    .filter(|case| case.subject_user_id.as_deref() != Some(cell.user_id()))
    .ok_or_else(not_shared)?;
    let server = server::server(&case.guild_id).await?;
    // The bot left the server: its cell shares nothing more.
    let server = (*server).as_ref().ok_or_else(not_shared)?;
    let name = server.name.clone();
    Ok((case, name))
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
    let (case, server_name) = entrusted_case(db, &cell, &case_id).await?;

    if viewed(db, &cell, &case_id, Some(FROM_NETWORK)).await? {
        // The journal of the server of the case says who read it, and from where.
        let home = alerts::server_name(cell.guild_id()).await;
        let details =
            format!("Référent du réseau : dossier {case_id} ouvert depuis la cellule de {home}.");
        let entry = journal::Entry {
            module: JOURNAL,
            action: "Consultation Cellule de suivi",
            details: &details,
            kind: "Sécurité",
            channel_id: None,
        };
        journal::note_in(db, &cell.member, &case.guild_id, entry, server_name.clone()).await;
    }

    let notes = search!(note::Entity => CaseId eq case_id.as_str(), asc CreatedAt)
        .all(db)
        .await?;
    let (of_server, of_case) = (case.guild_id.as_str(), context(&case_id));
    let item = SharedCase {
        id: &case.id,
        guild_name: &server_name,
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
