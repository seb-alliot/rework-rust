//! The pages created for the modules that have none: those already written for
//! the website, published, then a draft for each module of the registry.
//!
//! `written_pages.json` and `module_drafts.json` are the bot's
//! (`featurePageRichSeeds.ts`, `featurePageSeeds.ts`).
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base::common::database::db::now;
use entities_settings::feature_page::{ActiveModel, Column, Entity};
use guild_core::modules::{MODULES, Module};

#[derive(Deserialize)]
struct Slug {
    fr: String,
    en: String,
}

#[derive(Deserialize)]
struct WrittenPage {
    key: String,
    slug: Slug,
    modules: Vec<String>,
    position: i32,
    content: Value,
}

/// What the registry doesn't say of a module: its addresses, and its texts in
/// English.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    slug: Slug,
    /// When the registry's isn't the one of the website's catalogue.
    name_fr: Option<String>,
    name_en: String,
    description_en: String,
}

static WRITTEN_PAGES: LazyLock<Vec<WrittenPage>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("written_pages.json")).expect("the written pages are valid")
});

static DRAFTS: LazyLock<HashMap<String, Draft>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("module_drafts.json")).expect("the drafts are valid")
});

/// The modules the import has nothing for.
pub fn modules_without_draft() -> Vec<&'static str> {
    let modules = MODULES
        .iter()
        .filter(|module| !module.core && !DRAFTS.contains_key(&module.key));
    modules.map(|module| module.key.as_str()).collect()
}

fn draft_text(name: &str, title: String, description: &str, section: &str) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "h1": name,
        "lead": description,
        "sections": [{ "h2": section, "body": description }],
        "faq": [],
    })
}

fn draft_page(module: &Module, draft: &'static Draft, position: i32) -> WrittenPage {
    let name_fr = draft.name_fr.as_deref().unwrap_or(&module.name);
    let name_en = draft.name_en.as_str();
    WrittenPage {
        key: module.key.clone(),
        slug: Slug {
            fr: draft.slug.fr.clone(),
            en: draft.slug.en.clone(),
        },
        modules: vec![name_fr.to_string(), name_en.to_string()],
        position,
        content: json!({
            "fr": draft_text(
                name_fr,
                format!("{name_fr} : bot Discord · Kotbo"),
                &module.description,
                "Ce que fait le module",
            ),
            "en": draft_text(
                name_en,
                format!("{name_en}: Discord bot · Kotbo"),
                &draft.description_en,
                "What the module does",
            ),
        }),
    }
}

/// What an import did.
pub struct Imported {
    pub created: usize,
    pub published: usize,
    pub skipped: usize,
}

/// Creates the missing pages. One already there, by its key or by one of its
/// addresses, is left as it is.
pub async fn run(db: &ADb, actor_id: &str) -> Result<Imported, DbErr> {
    let existing: Vec<(String, String, String, i32)> = Entity::find()
        .select_only()
        .columns([
            Column::Key,
            Column::SlugFr,
            Column::SlugEn,
            Column::Position,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let written = WRITTEN_PAGES.len();
    let first = i32::try_from(written).unwrap_or(0);
    let mut position = existing.iter().map(|page| page.3).fold(first, i32::max);
    let (mut keys, mut french, mut english) = (HashSet::new(), HashSet::new(), HashSet::new());
    for (key, slug_fr, slug_en, _) in existing {
        keys.insert(key);
        french.insert(slug_fr);
        english.insert(slug_en);
    }

    let drafts: Vec<WrittenPage> = MODULES
        .iter()
        .filter(|module| !module.core && !module.paused)
        .filter_map(|module| Some((module, DRAFTS.get(&module.key)?)))
        .map(|(module, draft)| {
            position += 1;
            draft_page(module, draft, position)
        })
        .collect();
    let pages = WRITTEN_PAGES
        .iter()
        .map(|page| (page, true))
        .chain(drafts.iter().map(|page| (page, false)));

    let mut done = Imported {
        created: 0,
        published: 0,
        skipped: 0,
    };
    let mut added = Vec::new();
    for (page, is_published) in pages {
        let is_known = keys.contains(&page.key)
            || french.contains(&page.slug.fr)
            || english.contains(&page.slug.en);
        if is_known {
            done.skipped += 1;
            continue;
        }
        keys.insert(page.key.clone());
        french.insert(page.slug.fr.clone());
        english.insert(page.slug.en.clone());
        done.created += 1;
        done.published += usize::from(is_published);
        added.push(ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            key: Set(page.key.clone()),
            slug_fr: Set(page.slug.fr.clone()),
            slug_en: Set(page.slug.en.clone()),
            modules: Set(Some(page.modules.clone())),
            content: Set(page.content.clone()),
            published: Set(is_published),
            position: Set(page.position),
            updated_by: Set(Some(actor_id.to_string())),
            updated_at: Set(now()),
            ..Default::default()
        });
    }
    if !added.is_empty() {
        Entity::insert_many(added)
            .exec_without_returning(db)
            .await?;
    }
    Ok(done)
}
