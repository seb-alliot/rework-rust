//! The pages as the console lists them: their texts stay in the database, but
//! for the drafts, whose list says what they lack, and for the page opened.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::{
        Condition,
        sea_query::{CaseStatement, Expr, extension::postgres::PgExpr},
    },
};

use super::{
    FeaturePagesAnswer, import, site_build,
    text::{Content, name_in},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use bot_administrators::Admin;
use entities_settings::feature_page::{Column, Entity};

/// A page of the list: its id, key, addresses, modules, state, place and date,
/// its names in French and in English, then its whole text when it is needed.
type Listed = (
    String,
    String,
    String,
    String,
    Option<Vec<String>>,
    bool,
    i32,
    NaiveDateTime,
    Option<Value>,
    Option<Value>,
    Option<Value>,
);

/// What [`read`](super::read) answers, with the whole text of the page `open`
/// alone: the others only have their names. What a page lacks is said of the
/// drafts and of the page opened.
pub async fn read_listed(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    open: &str,
) -> Result<Response, Failure> {
    let name = |language: &str| {
        Expr::col(Column::Content)
            .get_json_field(language)
            .get_json_field("name")
    };
    let is_needed = Condition::any()
        .add(Column::Published.eq(false))
        .add(Column::Id.eq(open));
    let needed: Expr = CaseStatement::new()
        .case(is_needed, Expr::col(Column::Content))
        .into();
    let pages: Vec<Listed> = search!(Entity => asc Position, asc Key)
        .into_select()
        .select_only()
        .columns([
            Column::Id,
            Column::Key,
            Column::SlugFr,
            Column::SlugEn,
            Column::Modules,
            Column::Published,
            Column::Position,
            Column::UpdatedAt,
        ])
        .column_as(name("fr"), "name_fr")
        .column_as(name("en"), "name_en")
        .column_as(needed, "needed_content")
        .into_tuple()
        .all(&engine.db)
        .await?;
    let pages = pages.into_iter().map(|page| shown(page, open)).collect();
    Ok(Json(FeaturePagesAnswer {
        pages,
        rebuild_configured: site_build::is_configured(),
        modules_without_seed: import::modules_without_draft(),
    })
    .into_response())
}

#[derive(Serialize)]
struct Slugs {
    fr: String,
    en: String,
}

#[derive(Serialize)]
struct Name {
    name: String,
}

/// The whole text of a page, or its names alone.
#[derive(Serialize)]
#[serde(untagged)]
enum ShownText {
    Whole(Box<Content>),
    Names { fr: Name, en: Name },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownListed {
    id: String,
    key: String,
    slug: Slugs,
    modules: Vec<String>,
    content: ShownText,
    published: bool,
    position: i32,
    updated_at: String,
    missing: Vec<String>,
}

fn shown(page: Listed, open: &str) -> ShownListed {
    let (id, key, fr, en, modules, published, position, updated_at, name_fr, name_en, content) =
        page;
    let content = content.as_ref().map(Content::read);
    let missing = content.as_ref().map(Content::missing).unwrap_or_default();
    let name = |sent: Option<&Value>| Name {
        name: name_in(sent),
    };
    let content = match content {
        Some(content) if id == open => ShownText::Whole(Box::new(content)),
        _ => ShownText::Names {
            fr: name(name_fr.as_ref()),
            en: name(name_en.as_ref()),
        },
    };
    ShownListed {
        id,
        key,
        slug: Slugs { fr, en },
        modules: modules.unwrap_or_default(),
        content,
        published,
        position,
        updated_at: iso_date(&updated_at),
        missing,
    }
}
