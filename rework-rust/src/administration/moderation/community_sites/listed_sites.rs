//! `GET /api/admin/sites`: the community sites, the last changed first, among all
//! of them or those a search is about.
use runique::{prelude::*, utils::aliases::ADb};

use base_auth::signed_in::SignedIn;
use base_web::response::Failure;
use base_writing::{format::iso_date, sent_values::cut_text};
use bot_administrators::enter;
use entities_websites::{
    community_site as site, site_page as page,
    site_report::{self as report, SiteReportStatus},
};
use guild_core::user::guilds;

const MOST_SITES: u64 = 100;
const LONGEST_SEARCH: usize = 60;

#[derive(Deserialize)]
pub struct Search {
    #[serde(default)]
    q: String,
}

#[derive(Serialize)]
struct SitesAnswer<'a> {
    sites: Vec<ListedSite<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedSite<'a> {
    id: &'a str,
    guild_id: &'a str,
    slug: &'a str,
    name: Option<&'a str>,
    published: bool,
    suspended_at: Option<String>,
    suspended_reason: Option<&'a str>,
    updated_at: String,
    #[serde(rename = "_count")]
    count: Count,
    guild_name: Option<&'a str>,
}

#[derive(Serialize)]
struct Count {
    pages: i64,
    /// Those nobody settled yet.
    reports: i64,
}

/// How many pages each of the sites `ids` has.
async fn pages_of(db: &ADb, ids: &[&str]) -> Result<HashMap<String, i64>, DbErr> {
    let counted: Vec<(String, i64)> = page::Entity::find()
        .select_only()
        .column(page::Column::SiteId)
        .column_as(page::Column::Id.count(), "pages")
        .filter(page::Column::SiteId.is_in(ids.iter().copied()))
        .group_by(page::Column::SiteId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counted.into_iter().collect())
}

/// How many open reports each of the sites `ids` has.
async fn open_reports_of(db: &ADb, ids: &[&str]) -> Result<HashMap<String, i64>, DbErr> {
    let counted: Vec<(String, i64)> = report::Entity::find()
        .select_only()
        .column(report::Column::SiteId)
        .column_as(report::Column::Id.count(), "reports")
        .filter(report::Column::SiteId.is_in(ids.iter().copied()))
        .filter(report::Column::Status.eq(SiteReportStatus::Open))
        .group_by(report::Column::SiteId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counted.into_iter().collect())
}

/// `GET /api/admin/sites`.
pub async fn read_sites(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Query(Search { q }): Query<Search>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let lowered = q.trim().to_lowercase();
    let searched = cut_text(&lowered, LONGEST_SEARCH);
    let sites = if searched.is_empty() {
        search!(site::Entity => desc UpdatedAt)
    } else {
        search!(site::Entity =>
            or(Slug contains searched, GuildId eq searched, Name icontains searched),
            desc UpdatedAt)
    };
    let sites = sites.limit(MOST_SITES).all(db).await?;

    let ids: Vec<&str> = sites.iter().map(|site| site.id.as_str()).collect();
    let (pages, reports, servers) = tokio::join!(
        pages_of(db, &ids),
        open_reports_of(db, &ids),
        guilds::of_bot()
    );
    let (pages, reports) = (pages?, reports?);
    // Discord out of reach only costs the names.
    let servers = servers.inspect_err(|error| {
        tracing::warn!(%error, "serveurs du bot illisibles");
    });
    let servers: HashMap<&str, &str> = servers
        .iter()
        .flat_map(|servers| servers.iter())
        .map(|server| (server.id.as_str(), server.name.as_str()))
        .collect();
    let counted = |counts: &HashMap<String, i64>, id: &str| counts.get(id).copied().unwrap_or(0);
    let sites = sites
        .iter()
        .map(|site| ListedSite {
            id: &site.id,
            guild_id: &site.guild_id,
            slug: &site.slug,
            name: site.name.as_deref(),
            published: site.published,
            suspended_at: site.suspended_at.as_ref().map(iso_date),
            suspended_reason: site.suspended_reason.as_deref(),
            updated_at: iso_date(&site.updated_at),
            count: Count {
                pages: counted(&pages, &site.id),
                reports: counted(&reports, &site.id),
            },
            guild_name: servers.get(site.guild_id.as_str()).copied(),
        })
        .collect();
    Ok(Json(SitesAnswer { sites }).into_response())
}
