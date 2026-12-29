//! `GET /templates`: the site templates a server can start from, Kotbo's own first, then
//! those the servers shared. Sharing one, applying it, undoing it, reporting it and
//! deleting it stay with the bot.
mod official;

use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::Condition;

use super::{SiteMember, document::normalized};
use base_web::{request::non_empty, response::Failure};
use base_writing::format::{IsoDate, without_accents};
use entities_websites::site_template as template;
use guild_core::language::spoken_on;

const CATEGORIES: [&str; 7] = ["general", "gaming", "rp", "esport", "etude", "dev", "autre"];
const MOST_LISTED: u64 = 200;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    category: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    q: Option<String>,
}

impl Asked {
    /// What a page of the dashboard asks for.
    pub fn of(category: Option<&str>, search: &str) -> Self {
        Self {
            category: category.map(str::to_string),
            q: Some(search.to_string()),
        }
    }
}

#[derive(Serialize)]
struct Answer {
    templates: Vec<Template>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Template {
    id: String,
    /// One of Kotbo's own.
    official: bool,
    name: String,
    description: Option<String>,
    category: String,
    lang: String,
    theme: String,
    theme_settings: Value,
    /// The document of its home page, its thumbnail is drawn from.
    home: Option<Value>,
    page_count: usize,
    uses: i32,
    /// Shared by this server.
    mine: bool,
    created_at: Option<IsoDate>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let asked_category = asked.category.as_deref();
    let category = CATEGORIES
        .into_iter()
        .find(|category| Some(*category) == asked_category);

    // One hidden after too many reports is still seen by the server that shared it.
    let is_seen = Condition::any()
        .add(template::Column::Hidden.eq(false))
        .add(template::Column::AuthorGuildId.eq(guild_id));
    let mut shared = search!(template::Entity => desc Uses, desc CreatedAt).filter(is_seen);
    if let Some(category) = category {
        shared = shared.filter(template::Column::Category.eq(category));
    }
    let (lang, shared) = tokio::join!(spoken_on(db, guild_id), shared.limit(MOST_LISTED).all(db));

    let mut templates = official::all(lang);
    if let Some(category) = category {
        templates.retain(|template| template.category == category);
    }
    templates.extend(shared?.into_iter().map(|row| shown(row, guild_id)));
    let search = folded(asked.q.as_deref().unwrap_or_default());
    if !search.is_empty() {
        templates.retain(|template| {
            let description = template.description.as_deref().unwrap_or_default();
            folded(&format!("{} {description}", template.name)).contains(&search)
        });
    }
    Ok(Json(Answer { templates }).into_response())
}

fn shown(row: template::Model, guild_id: &str) -> Template {
    let pages = row.pages.as_array().map_or(&[][..], Vec::as_slice);
    let home = pages.iter().find(|page| page["isHome"] == true);
    let home = home
        .or(pages.first())
        .map(|page| normalized(&page["content"]));
    Template {
        official: false,
        home,
        page_count: pages.len(),
        mine: row.author_guild_id == guild_id,
        created_at: Some(IsoDate(row.created_at)),
        id: row.id,
        name: row.name,
        description: row.description,
        category: row.category,
        lang: row.lang,
        theme: row.theme,
        theme_settings: row.theme_settings,
        uses: row.uses,
    }
}

/// A text as the search compares it: no accents, no capitals, single spaces.
fn folded(text: &str) -> String {
    let text = without_accents(text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
