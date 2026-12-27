//! `/admin/gdpr`: everything kept about a person, counted before it is
//! downloaded, as `admin/Gdpr.svelte`. `?user=`: who. The bot collects it, and
//! writes it to the journal.
use runique::prelude::*;

use administration_frame::{
    console::Console,
    figures::{Tile, discord_image},
    visit::Visit,
};
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, number, text, text_with},
};

const TEMPLATE: &str = "pages/administration/gdpr_export.html";
const PATH: &str = "/admin/gdpr";

const TEXTS: &[&str] = &[
    "d7_gdpr_collect_hint",
    "d7_gdpr_download_error",
    "d7_gdpr_download_success",
    "d7_gdpr_download_zip",
    "d7_gdpr_id_placeholder",
    "d7_gdpr_no_data_retained",
    "d7_gdpr_user_id_label",
    "d7_search",
];

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    user: String,
}

#[derive(Deserialize)]
struct Preview {
    meta: Meta,
    identity: Identity,
    categories: Vec<Kept>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    user_id: String,
    username: Option<String>,
    global_name: Option<String>,
    total_records: i64,
    guild_count: i64,
    /// What couldn't be collected.
    errors: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    discord_user: Option<DiscordUser>,
    guilds: Vec<Server>,
}

#[derive(Deserialize)]
struct DiscordUser {
    #[serde(rename = "avatarURL")]
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct Server {
    name: String,
}

/// A kind of data, and the tables it is in.
#[derive(Deserialize)]
struct Kept {
    label: String,
    description: String,
    count: i64,
    tables: Vec<Table>,
}

#[derive(Deserialize)]
struct Table {
    label: String,
    count: i64,
}

/// What `pages/administration/gdpr_export.html` shows.
#[derive(Serialize)]
struct GdprExport {
    asked: String,
    failure: Option<String>,
    /// Nothing before a search.
    person: Option<Person>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Person {
    id: String,
    name: String,
    global_name: Option<String>,
    avatar: Option<String>,
    servers: Vec<String>,
    tiles: Vec<Tile>,
    /// How many warnings, then each of them.
    warned: String,
    warnings: Vec<String>,
    categories: Vec<Category>,
}

#[derive(Serialize)]
struct Category {
    label: String,
    description: String,
    count: String,
    tables: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    label: String,
    count: String,
}

/// As the bot accepts it.
fn is_user_id(id: &str) -> bool {
    (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

pub async fn gdpr_export(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let asked = asked.user.trim().to_string();
    let (person, failure) = if asked.is_empty() {
        (None, None)
    } else if is_user_id(&asked) {
        let address = format!("/api/admin/gdpr/{asked}/preview");
        match visit.ask_bot_or_say::<Preview>(&address).await {
            Ok(preview) => (Some(Person::of(preview)), None),
            Err(why) => (None, Some(why)),
        }
    } else {
        (None, Some(text("d7_gdpr_invalid_id")))
    };
    let console = Console::of(&visit.session, PATH).described(text("d7_gdpr_export_subtitle"));
    let page = GdprExport {
        asked,
        failure,
        person,
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "gdpr", &page).await
}

impl Person {
    fn of(preview: Preview) -> Self {
        let Preview {
            meta,
            identity,
            categories,
        } = preview;
        let tile = |label: &str, value: i64, icon, tone| Tile {
            label: text(label),
            value: number(value),
            hint: String::new(),
            icon,
            tone,
            spark: None,
            href: "",
        };
        let warned = number(meta.errors.len() as i64);
        let avatar = identity.discord_user.and_then(|user| user.avatar_url);
        Self {
            tiles: vec![
                tile("d7_gdpr_records", meta.total_records, "database", "primary"),
                tile(
                    "d7_gdpr_categories",
                    categories.len() as i64,
                    "layers",
                    "info",
                ),
                tile("d7_gdpr_servers", meta.guild_count, "server", "neutral"),
            ],
            id: meta.user_id,
            name: meta
                .username
                .unwrap_or_else(|| text("d7_gdpr_unknown_user")),
            global_name: meta.global_name,
            avatar: discord_image(avatar.as_deref()),
            servers: identity
                .guilds
                .into_iter()
                .map(|server| server.name)
                .collect(),
            warned: text_with("d7_gdpr_collect_warnings", &[("count", &warned)]),
            warnings: meta.errors,
            categories: categories.into_iter().map(Category::of).collect(),
        }
    }
}

impl Category {
    fn of(kept: Kept) -> Self {
        Self {
            label: kept.label,
            description: kept.description,
            count: number(kept.count),
            tables: kept
                .tables
                .into_iter()
                .map(|table| Line {
                    label: table.label,
                    count: number(table.count),
                })
                .collect(),
        }
    }
}
