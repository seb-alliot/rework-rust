//! The period and the filters of Analytics, and how the chart is shown: all in
//! the address, kept by every link of the page.
mod addresses;
mod asked;
mod panels;
mod settings;

use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

pub use addresses::SavedPayload;
pub use asked::{Asked, ChartView, Period};
pub use panels::{Choice, FilterPanels};
pub use settings::Settings;

const USUAL_DAYS: u32 = 30;

#[derive(Serialize)]
pub struct Field {
    pub name: &'static str,
    pub value: String,
}

/// What the bot knows of the server to filter by.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Options {
    categories: Vec<Category>,
    roles: Vec<Role>,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Category {
    id: Option<String>,
    name: Option<String>,
    #[serde(default)]
    channels: Vec<Channel>,
}

#[derive(Deserialize)]
struct Channel {
    id: String,
    name: String,
    kind: String,
}

#[derive(Deserialize)]
struct Role {
    id: String,
    name: String,
    color: String,
    members: i64,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    members: i64,
}

impl Options {
    /// Where a message can be sent: every channel but the voice ones, named
    /// with its category.
    pub fn text_channels(&self) -> Vec<Choice> {
        self.categories
            .iter()
            .flat_map(|category| {
                category
                    .channels
                    .iter()
                    .filter(|channel| channel.kind != "voice")
                    .map(|channel| Choice {
                        id: channel.id.clone(),
                        name: match category.name.as_deref().filter(|name| !name.is_empty()) {
                            Some(category) => format!("#{} · {category}", channel.name),
                            None => format!("#{}", channel.name),
                        },
                        color: None,
                    })
            })
            .collect()
    }

    /// The roles to compare, by their name alone.
    pub fn compare_roles(&self) -> Vec<Choice> {
        self.roles
            .iter()
            .map(|role| Choice {
                id: role.id.clone(),
                name: role.name.clone(),
                color: (role.color != "#000000").then(|| role.color.clone()),
            })
            .collect()
    }

    /// The categories and channels to compare.
    pub fn compare_places(&self) -> Vec<Choice> {
        self.categories
            .iter()
            .flat_map(|category| {
                let folder = category.id.as_ref().map(|id| Choice {
                    id: id.clone(),
                    name: format!(
                        "{} · {}",
                        text("anx_cmp_category"),
                        category.name.as_deref().unwrap_or_default()
                    ),
                    color: None,
                });
                folder
                    .into_iter()
                    .chain(category.channels.iter().map(|channel| Choice {
                        id: channel.id.clone(),
                        name: format!("#{}", channel.name),
                        color: None,
                    }))
            })
            .collect()
    }
}
