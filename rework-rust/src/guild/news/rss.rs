//! `GET /api/public/rss/{guild_id}[/{category}[/{subcategory}]]`: the published
//! articles of a server as a feed anyone may follow.
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::{ExprTrait, Func};

use super::published;
use base_discord_people::identities;
use base_settings::{SETTINGS, text};
use base_web::{request::text_asked, response::Failure};
use base_writing::format::is_discord_id;
use entities_channels::news_article as article;
use entities_servers::guild;
use guild_core::network::data_server;

const HEADERS: [(&str, &str); 2] = [
    ("content-type", "application/rss+xml; charset=utf-8"),
    ("cache-control", "public, max-age=300"),
];
/// Only its name is read.
const ICON_SIZE: u16 = 64;

#[derive(Deserialize)]
pub struct FeedInPath {
    guild_id: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    subcategory: Option<String>,
}

/// Whether XML 1.0 takes `letter`: no control character but the tabulation and
/// the ends of line.
fn is_written(letter: char) -> bool {
    letter >= ' ' || matches!(letter, '\t' | '\n' | '\r')
}

/// `text` between two tags or in an attribute.
fn escaped(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for letter in text.chars().filter(|letter| is_written(*letter)) {
        match letter {
            '&' => written.push_str("&amp;"),
            '<' => written.push_str("&lt;"),
            '>' => written.push_str("&gt;"),
            '"' => written.push_str("&quot;"),
            '\'' => written.push_str("&apos;"),
            letter => written.push(letter),
        }
    }
    written
}

/// `text` as it is, in a block. What would close the block is cut in two: the
/// staff wrote it, not us.
fn as_is(text: &str) -> String {
    let text: String = text.chars().filter(|letter| is_written(*letter)).collect();
    format!("<![CDATA[{}]]>", text.replace("]]>", "]]]]><![CDATA[>"))
}

/// A date as a feed writes them: `Sun, 20 Dec 2026 18:30:00 GMT`.
fn feed_date(date: DateTime<Utc>) -> String {
    date.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

fn item(article: &article::Model, link: &str) -> String {
    let filled = |text: Option<&String>| text.cloned().filter(|text| !text.is_empty());
    let about = filled(article.summary.as_ref()).unwrap_or_else(|| article.content.clone());
    let about = if about.is_empty() {
        String::new()
    } else {
        as_is(&about)
    };
    let picture = filled(article.image_url.as_ref())
        .map(|url| {
            let url = escaped(&url);
            format!("<media:content url=\"{url}\" medium=\"image\" />")
        })
        .unwrap_or_default();
    format!(
        "    <item>
      <title>{}</title>
      <link>{link}</link>
      <guid isPermaLink=\"false\">{}</guid>
      <pubDate>{}</pubDate>
      <author>{}</author>
      <category>{}</category>
      <description>{about}</description>
      {picture}
    </item>",
        as_is(&article.title),
        escaped(&article.id),
        feed_date(article.published_at.and_utc()),
        as_is(&article.author_name),
        as_is(&article.category),
    )
}

/// The articles of a feed.
#[derive(Default)]
struct Wanted {
    category: Option<String>,
    subcategory: Option<String>,
}

impl Wanted {
    /// The address of the feed itself.
    fn address(&self, guild_id: &str) -> String {
        let api = text("VITE_API_URL").unwrap_or_default();
        let mut address = format!("{api}/api/public/rss/{guild_id}");
        if let Some(category) = &self.category {
            for part in [Some(category), self.subcategory.as_ref()]
                .into_iter()
                .flatten()
            {
                address.push('/');
                address.push_str(&runique::urlencoding::encode(part));
            }
        }
        address
    }

    async fn articles(&self, db: &ADb, data_id: &str) -> Result<Vec<article::Model>, DbErr> {
        let mut articles = published(data_id);
        if let Some(category) = &self.category {
            articles = articles.filter(is_named(article::Column::Category, category));
        }
        if let Some(subcategory) = &self.subcategory {
            articles = articles.filter(is_named(article::Column::Subcategory, subcategory));
        }
        articles.all(db).await
    }
}

/// Whether `column` holds `name`, whatever its case.
fn is_named(column: article::Column, name: &str) -> Expr {
    Expr::from(Func::lower(Expr::col(column))).eq(name.to_lowercase())
}

fn feed(name: &str, guild_id: &str, wanted: &Wanted, articles: &[article::Model]) -> String {
    let link = escaped(&format!("{}/{guild_id}/news", SETTINGS.dashboard_url));
    let items: Vec<String> = articles.iter().map(|one| item(one, &link)).collect();
    let about = format!("Flux RSS des actualités et patch notes rédigés par le staff de {name}");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>
<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\" xmlns:media=\"http://search.yahoo.com/mrss/\">
  <channel>
    <title>{}</title>
    <link>{link}</link>
    <description>{}</description>
    <language>fr</language>
    <lastBuildDate>{}</lastBuildDate>
    <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\" />
{}
  </channel>
</rss>",
        as_is(&format!("Actualités - {name}")),
        as_is(&about),
        feed_date(Utc::now()),
        escaped(&wanted.address(guild_id)),
        items.join("\n"),
    )
}

/// `GET /api/public/rss/{guild_id}`, with the category in the address or after
/// the `?`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(path): Path<FeedInPath>,
    Query(asked): Query<HashMap<String, String>>,
) -> Result<Response, Failure> {
    let guild_id = path.guild_id.as_str();
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    if !is_discord_id(guild_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.guild_id_invalid"));
    }
    let asked_as = |name: &str| text_asked(&asked, name).map(str::to_string);
    let wanted = Wanted {
        category: path.category.or_else(|| asked_as("category")),
        subcategory: path.subcategory.or_else(|| asked_as("subcategory")),
    };
    let db = &engine.db;
    let servers = search!(guild::Entity => Id eq guild_id).count(db).await?;
    if servers == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.guild_not_found"));
    }
    let data_id = data_server(db, guild_id).await;
    let (articles, server) = tokio::join!(
        wanted.articles(db, &data_id),
        identities::of_server(guild_id, ICON_SIZE)
    );
    let name = server.map_or_else(|| format!("Serveur {guild_id}"), |(name, _)| name);
    Ok((HEADERS, feed(&name, guild_id, &wanted, &articles?)).into_response())
}
