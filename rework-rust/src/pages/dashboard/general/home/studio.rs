//! The panel that arranges the blocks, and the layouts it offers.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use super::{SAID, layout};
use crate::{
    home_blocks::todo_list::{PutAside, Todo},
    layout::{Item, MODULES, TEMPLATES},
};
use dashboard_frame::visit::member_visit::Visit;
use entities_settings::dashboard_user_settings;
use guild_preferences as preferences;
use tools::{
    forms::menu_items::MenuItem,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, counted, text, text_with},
    },
};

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

/// What it takes to lay the page out.
#[derive(Serialize)]
pub(super) struct Studio {
    /// `/dashboard/{guild_id}/home`, where the page sends its changes.
    pub(super) here: String,
    /// The token of the link that opened the page, if it shares a layout.
    pub(super) shared: Option<String>,
    /// The whole layout, hidden blocks included, and the usual one: JSON.
    pub(super) layout: String,
    pub(super) usual: String,
    pub(super) library: Vec<Choice>,
    pub(super) templates: Vec<Choice>,
    pub(super) menu: Vec<MenuItem>,
    /// The texts of the script.
    pub(super) says: &'static Texts,
}

/// A block of the library, or a layout ready to use.
#[derive(Serialize)]
pub(super) struct Choice {
    pub(super) id: &'static str,
    pub(super) icon: &'static str,
    pub(super) title: String,
    pub(super) description: String,
    /// The blocks of a layout, those the member may see: JSON.
    pub(super) layout: String,
}

#[derive(Serialize)]
pub(super) struct Picture {
    src: String,
    credit: String,
    pub(super) href: &'static str,
}

/// What the member chose for their home page.
pub(super) struct Saved {
    /// `None` until they lay it out.
    pub(super) layout: Option<Value>,
    /// Of what there is to do.
    pub(super) aside: PutAside,
}

impl Saved {
    pub(super) async fn read(engine: &AEngine, visit: &Visit) -> Result<Self, DbErr> {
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
    pub(super) fn of(here: String, layout: &[Item], is_open: impl Fn(&str) -> bool) -> Self {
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
            says: kept_texts(&SAID),
        }
    }
}

/// How the server is doing, in a sentence.
pub(super) fn summary(todo: Option<&Todo>, unread: i64, guild: &str) -> String {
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
    pub(super) fn of_day(day: usize) -> Self {
        let (author, href) = PICTURES[day % PICTURES.len()];
        Self {
            src: format!("/greeting/day-{day}.jpg"),
            credit: text_with("home_photo_by", &[("author", author)]),
            href,
        }
    }
}
