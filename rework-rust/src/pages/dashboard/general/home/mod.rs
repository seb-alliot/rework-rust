//! `/dashboard/{guild_id}`: the home page of a server. Under the greeting and what
//! there is to do, the blocks the member chose, drawn from the layout they saved.
//! `?layout=channels-1-2,…` answers these blocks alone: the script of the page asks
//! for them while the member lays the page out, and what is changed in one of them is
//! answered the same way (`writes`).
mod activity_card;
mod blocks;
mod cards;
pub mod kept_layouts;
mod key_figures;
mod layout;
mod server_life;
mod server_team;
mod texts;
mod todo_list;
mod wellbeing_agenda;
pub mod writes;

use chrono::{Datelike, Timelike};
use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value, json};
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::pages::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{
        member_visit::Visit,
        menu_items::MenuItem,
        page_links::link_to,
        route_answers::read_answer,
        translated_texts::{Texts, counted, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    entities::dashboard_user_settings,
    guild::{home::tasks as waiting, preferences},
};
use activity_card::{Measure, Period};
use blocks::{Block, Sources};
use layout::{Item, MODULES, TEMPLATES};
use todo_list::{HomeTasks, PutAside, Todo};
use wellbeing_agenda::Agenda;

const TEMPLATE: &str = "pages/dashboard/general/home.html";

/// The blocks alone.
const BLOCKS: &str = "pages/dashboard/general/home_blocks.html";
const VOTE: &str = "https://top.gg/bot/1481651387317354598/vote";

/// What the script says by itself: the answer to a form says the rest.
const SAID: [&str; 12] = [
    "home_module_added",
    "home_name_required",
    "home_link_copied",
    "home_share_error",
    "home_preset_exported",
    "home_invalid_format",
    "home_json_import_error",
    "home_layout_exported",
    "home_imported_label",
    "home_my_layout",
    "home_current_export",
    "home_template_applied",
];

/// Who took the picture of each day of the week, Sunday first, and where it is
/// from (`apps/dashboard/public/greeting`).
const PICTURES: [(&str, &str); 7] = [
    (
        "Yang Zhiyuan (Unsplash)",
        "https://unsplash.com/photos/misty-mountains-shrouded-in-blue-twilight-fog-1758637689971-fe6124e7cabd",
    ),
    (
        "Chensiyuan (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:1_pano_cuiping_yangshuo_2016.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2013_Rainbow_over_Washfold.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2015_Ribblehead_Viaduct_1.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2015_Swaledale_from_Kisdon_Hill.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2013_Cogden_Bridge.jpg",
    ),
    (
        "Moahim (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2018_-_Ch%C3%A2teau_fort_de_Lourdes.jpg",
    ),
];

/// What the activity card shows, and the ranking whose whole list is open. A value
/// it doesn't know counts as none.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    period: Period,
    metric: Measure,
    all: Option<String>,
    /// Blocks asked for alone.
    layout: Option<String>,
    /// Of the link that shares a layout.
    #[serde(rename = "importPreset")]
    shared: Option<String>,
}

impl Asked {
    fn period(&self) -> Period {
        self.period
    }

    fn metric(&self) -> Measure {
        self.metric
    }

    /// What the links of the other blocks keep in the address.
    fn kept(&self) -> Vec<(&'static str, String)> {
        let mut kept = Vec::new();
        if self.period != Period::default() {
            kept.push(("period", self.period.days().to_string()));
        }
        if self.metric != Measure::default() {
            kept.push(("metric", self.metric.key().to_string()));
        }
        kept
    }
}

/// What `pages/dashboard/general/home.html` shows. A block without its data says so.
#[derive(Serialize)]
struct HomePage {
    greeting: String,
    summary: String,
    /// Said of `TodoPart` and of `BlocksPart`.
    is_part: bool,
    picture: Picture,
    vote: &'static str,
    todo: Option<Todo>,
    /// `None` out of the wellbeing cell, or when nothing is due.
    agenda: Option<Agenda>,
    blocks: Vec<Block>,
    studio: Studio,
    text: Texts,
}

/// What `home_blocks.html` shows.
#[derive(Serialize)]
struct BlocksPart {
    blocks: Vec<Block>,
    here: String,
    /// Once what it counts has changed: it takes the place of the one shown, and the
    /// bell of the top bar with it.
    summary: Option<String>,
    text: Texts,
}

/// What `_home_todo.html` shows.
#[derive(Serialize)]
struct TodoPart {
    todo: Option<Todo>,
    summary: String,
    is_part: bool,
    text: Texts,
}

/// What it takes to lay the page out.
#[derive(Serialize)]
struct Studio {
    /// `/dashboard/{guild_id}/home`, where the page sends its changes.
    here: String,
    /// The token of the link that opened the page, if it shares a layout.
    shared: Option<String>,
    /// The whole layout, hidden blocks included, and the usual one: JSON.
    layout: String,
    usual: String,
    library: Vec<Choice>,
    templates: Vec<Choice>,
    menu: Vec<MenuItem>,
    /// The texts of the script.
    says: Texts,
}

/// A block of the library, or a layout ready to use.
#[derive(Serialize)]
struct Choice {
    id: &'static str,
    icon: &'static str,
    title: String,
    description: String,
    /// The blocks of a layout, those the member may see: JSON.
    layout: String,
}

#[derive(Serialize)]
struct Picture {
    src: String,
    credit: String,
    href: &'static str,
}

/// What every answer of the page is made from.
struct Opened {
    shell: Shell,
    state: Overview,
    zone: Tz,
}

impl Opened {
    /// `None` for a server the database doesn't know.
    async fn read(engine: &AEngine, visit: &Visit) -> Result<Option<Self>, Failure> {
        let (shell, zone) = tokio::join!(
            page_frame::load(engine, &visit.member, "/"),
            visit.timezone(engine),
        );
        let zone = zone?;
        Ok(shell?.map(|(shell, state)| Self { shell, state, zone }))
    }

    /// The notifications left to read.
    fn unread(&self) -> i64 {
        self.shell.unread.values().sum()
    }

    fn is_open(&self, visit: &Visit, id: &str) -> bool {
        let manages = visit.member.access.can_manage_settings();
        layout::module_of(id).is_some_and(|module| module.is_open_to(manages, &self.state))
    }

    /// `items` with what they show, without those the member may not see.
    async fn blocks(
        &self,
        engine: &AEngine,
        visit: &Visit,
        asked: &Asked,
        mut items: Vec<Item>,
    ) -> Result<Vec<Block>, Failure> {
        items.retain(|item| self.is_open(visit, item.id));
        let from = Sources {
            engine,
            visit,
            state: &self.state,
            zone: &self.zone,
            asked,
            unread: self.unread(),
        };
        // On the heap: with every block of the page in it, it is the largest.
        Box::pin(blocks::load(&from, &items)).await
    }

    /// What there is to do, and the sentence that counts it.
    async fn waiting(
        &self,
        engine: &AEngine,
        visit: &Visit,
        mut aside: PutAside,
    ) -> (Option<Todo>, String) {
        let tasks = read_answer::<HomeTasks>(waiting::read(visit.engine(), visit.member.clone()));
        let todo = match tasks.await {
            Some(tasks) => {
                if aside.prune(&tasks) {
                    forget_snoozes(engine, visit, &tasks).await;
                }
                Some(Todo::of(tasks, &aside, visit.guild_id()))
            }
            None => None,
        };
        let summary = summary(todo.as_ref(), self.unread(), &self.state.guild_name);
        (todo, summary)
    }
}

/// Nothing is said when it fails: the next visit does it again.
async fn forget_snoozes(engine: &AEngine, visit: &Visit, tasks: &HomeTasks) {
    let user_id = &visit.member.session.user_id;
    let forget = |saved: Value| {
        let mut aside: PutAside = serde_json::from_value(saved).unwrap_or_default();
        aside.prune(tasks);
        json!(aside)
    };
    let written = preferences::change_home_todo(engine, visit.guild_id(), user_id, forget).await;
    if let Err(error) = written {
        tracing::warn!(%error, "sujets de l'accueil non rétablis");
    }
}

/// `/dashboard/{guild_id}/home`: what the page sends goes under it.
fn here(guild_id: &str) -> String {
    format!("{}/home", link_to(guild_id, "/"))
}

pub async fn home(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(opened) = Opened::read(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if let Some(written) = &asked.layout {
        let items = layout::asked_for(written);
        let part = BlocksPart {
            blocks: opened.blocks(&engine, &visit, &asked, items).await?,
            here: here(visit.guild_id()),
            summary: None,
            text: texts(texts::TEXTS),
        };
        return Ok(visit.show_part(BLOCKS, "home", &part).await);
    }

    let saved = Saved::read(&engine, &visit).await?;
    let layout = layout::complete(saved.layout.as_ref());
    // A layout saved before a right was withdrawn keeps the block: it isn't shown.
    let shown = layout.iter().filter(|item| item.visible).cloned().collect();
    let ((todo, summary), agenda, blocks) = tokio::join!(
        opened.waiting(&engine, &visit, saved.aside),
        Agenda::ask(&visit, &opened.state, &opened.zone),
        opened.blocks(&engine, &visit, &asked, shown),
    );
    let blocks = blocks?;
    let now = Utc::now().with_timezone(&opened.zone);
    let page = HomePage {
        greeting: text_with(
            match now.hour() {
                18.. => "home_greeting_evening",
                12.. => "home_greeting_afternoon",
                _ => "home_greeting_morning",
            },
            &[("name", &visit.member.session.username)],
        ),
        summary,
        is_part: false,
        picture: Picture::of_day(now.weekday().num_days_from_sunday() as usize),
        vote: VOTE,
        todo,
        agenda,
        blocks,
        studio: Studio {
            // As `layout_presets` draws them, so that it fits in an address.
            shared: asked.shared.clone().filter(|token| {
                let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
                !token.is_empty() && token.chars().all(fits)
            }),
            ..Studio::of(here(visit.guild_id()), &layout, |id| {
                opened.is_open(&visit, id)
            })
        },
        text: texts(texts::TEXTS),
    };

    Ok(visit.show(TEMPLATE, &opened.shell, "home", &page).await)
}

/// What the member chose for their home page.
struct Saved {
    /// `None` until they lay it out.
    layout: Option<Value>,
    /// Of what there is to do.
    aside: PutAside,
}

impl Saved {
    async fn read(engine: &AEngine, visit: &Visit) -> Result<Self, DbErr> {
        let (guild_id, user_id) = (visit.guild_id(), &visit.member.session.user_id);
        let settings = dashboard_user_settings::Entity::find()
            .filter(dashboard_user_settings::Column::GuildId.eq(guild_id))
            .filter(dashboard_user_settings::Column::UserId.eq(user_id.as_str()))
            .one(&engine.db);
        let (settings, aside) = tokio::try_join!(
            settings,
            preferences::home_todo(&engine.db, guild_id, user_id)
        )?;
        Ok(Self {
            layout: settings.and_then(|settings| settings.bento_layout),
            aside: serde_json::from_value(aside).unwrap_or_default(),
        })
    }
}

impl Studio {
    fn of(here: String, layout: &[Item], is_open: impl Fn(&str) -> bool) -> Self {
        let written = |items: &[Item]| serde_json::to_string(items).unwrap_or_default();
        let item = |name: &str, icon, opens, step| MenuItem {
            label: text(name),
            description: text(&format!("{name}_desc")),
            icon,
            opens,
            step,
            ..MenuItem::default()
        };
        Self {
            here,
            shared: None,
            layout: written(layout),
            usual: written(&layout::complete(None)),
            library: MODULES
                .iter()
                .filter(|module| is_open(module.id))
                .map(|module| Choice {
                    id: module.id,
                    icon: module.icon,
                    title: text(&module.text_name("title")),
                    description: text(&module.text_name("desc")),
                    layout: String::new(),
                })
                .collect(),
            templates: TEMPLATES
                .iter()
                .map(|template| {
                    let mut items = template.items();
                    items.retain(|item| is_open(item.id));
                    Choice {
                        id: template.id,
                        icon: template.icon,
                        title: text(&format!("home_tpl_{}", template.id)),
                        description: text(&format!("home_tpl_{}_desc", template.id)),
                        layout: written(&items),
                    }
                })
                .collect(),
            menu: vec![
                item("home_edit_presets", "layers", "home-presets", ""),
                item("home_edit_export", "download", "", "exports-layout"),
                item("home_edit_reset", "rotate-ccw", "home-reset", ""),
            ],
            says: texts(&SAID),
        }
    }
}

/// How the server is doing, in a sentence.
fn summary(todo: Option<&Todo>, unread: i64, guild: &str) -> String {
    let Some(todo) = todo else {
        return text("home_todo_error");
    };
    let tasks = i64::try_from(todo.count).unwrap_or(i64::MAX);
    let tasks = (tasks > 0).then(|| counted(tasks, "home_tasks_one", "home_tasks_count"));
    let unread =
        (unread > 0).then(|| counted(unread, "home_notifications_one", "home_notifications_count"));
    let parts = match (tasks, unread) {
        (None, None) => return text_with("home_all_good", &[("guild", guild)]),
        (Some(tasks), Some(unread)) => {
            text_with("home_both", &[("first", &tasks), ("second", &unread)])
        }
        (Some(only), None) | (None, Some(only)) => only,
    };
    text_with(
        "home_subtitle_issues",
        &[("parts", &parts), ("guild", guild)],
    )
}

impl Picture {
    fn of_day(day: usize) -> Self {
        let (author, href) = PICTURES[day % PICTURES.len()];
        Self {
            src: format!("/greeting/day-{day}.jpg"),
            credit: text_with("home_photo_by", &[("author", author)]),
            href,
        }
    }
}
