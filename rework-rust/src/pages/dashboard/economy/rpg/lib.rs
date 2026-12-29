//! `/dashboard/{guild_id}/rpg`: the game of the server, a tab at a time.
mod adventures;
mod bestiary;
mod deletion;
mod dungeons;
mod figures;
mod fishing;
mod guilds;
mod kept;
pub mod lines;
mod page_content;
mod page_texts;
mod prizes;
mod quests;
mod raid;
mod recipes;
mod routes;
mod rules;
mod tabs;
mod titles;
mod tower;
pub mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::{Known, show};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/economy/rpg.html";

/// The same without what is around it.
const PART: &str = "pages/dashboard/economy/_rpg_content.html";

const PATH: &str = "/rpg";

/// The module, and the section of the dashboard.
const MODULE: &str = "economy";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Recipes,
    Bestiary,
    Dungeons,
    Tower,
    Fishing,
    Raid,
    Quests,
    Titles,
    Adventures,
    Guilds,
    Rules,
}

impl Tab {
    const ALL: [Self; 11] = [
        Self::Recipes,
        Self::Bestiary,
        Self::Dungeons,
        Self::Tower,
        Self::Fishing,
        Self::Raid,
        Self::Quests,
        Self::Titles,
        Self::Adventures,
        Self::Guilds,
        Self::Rules,
    ];

    /// As the Svelte dashboard names it in its address.
    fn path(self) -> &'static str {
        match self {
            Self::Recipes => PATH,
            Self::Bestiary => "/rpg/bestiaire",
            Self::Dungeons => "/rpg/donjons",
            Self::Tower => "/rpg/tour",
            Self::Fishing => "/rpg/peche",
            Self::Raid => "/rpg/raid",
            Self::Quests => "/rpg/quetes",
            Self::Titles => "/rpg/titres",
            Self::Adventures => "/rpg/aventures",
            Self::Guilds => "/rpg/guildes",
            Self::Rules => "/rpg/regles",
        }
    }

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Recipes => ("eco_tab_recipes", "wrench"),
            Self::Bestiary => ("eco_tab_bestiary", "ghost"),
            Self::Dungeons => ("eco_tab_dungeons", "door-open"),
            Self::Tower => ("eco_tab_tower", "building"),
            Self::Fishing => ("eco_tab_fish", "fish"),
            Self::Raid => ("eco_tab_raid", "crown"),
            Self::Quests => ("eco_tab_quests", "list-checks"),
            Self::Titles => ("eco_tab_titles", "award"),
            Self::Adventures => ("eco_tab_events", "compass"),
            Self::Guilds => ("eco_tab_guilds", "shield"),
            Self::Rules => ("eco_tab_rules", "sliders-horizontal"),
        }
    }

    fn at(segment: &str) -> Option<Self> {
        if segment.is_empty() || segment == "recettes" {
            return Some(Self::Recipes);
        }
        let is_there = |tab: &Self| tab.path().strip_prefix("/rpg/") == Some(segment);
        Self::ALL.into_iter().find(is_there)
    }
}

/// `/economy/config`, as the bot answers it.
#[derive(Deserialize)]
struct Saved {
    config: Config,
}

/// The settings of the economy the game depends on.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    /// Off, members neither earn nor spend, whatever the module says.
    enabled: bool,
    guilds_enabled: bool,
    /// The next two belong to the clans.
    #[serde(default)]
    clans_enabled: bool,
    #[serde(default)]
    clan_points_from_rpg: bool,
    currency_name: String,
    currency_emoji: String,
    /// The image itself, `data:image/…`.
    currency_icon: Option<String>,
    boss_difficulty: String,
    monster_difficulty: String,
    /// Who the teams are: the clans of the server, or the guilds of the game.
    raid_team_mode: String,
    #[serde(flatten)]
    raid: raid::Settings,
    /// Among the rest, the rules of the game, by name.
    #[serde(flatten)]
    others: Map<String, Value>,
}

impl Config {
    fn is_by_guilds(&self) -> bool {
        self.raid_team_mode == quests::GUILD
    }

    fn has_teams(&self, are_guilds: bool) -> bool {
        if are_guilds {
            self.guilds_enabled
        } else {
            self.clans_enabled
        }
    }
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// What is being written.
    edit: Option<String>,
    /// `boss` or `monster` in the bestiary.
    new: Option<String>,
    /// The creatures listed.
    kind: Option<String>,
    /// The series of fish whose reward is being written.
    reward: Option<String>,
    /// The guilds looked for.
    q: Option<String>,
    /// `clan`: the tower of the clans.
    mode: Option<String>,
    /// The section of the tower.
    view: Option<String>,
    /// The part of that section.
    part: Option<String>,
}

impl Asked {
    /// Whether a form may open, over something or for something new.
    fn is_writing(&self) -> bool {
        self.edit.is_some() || self.new.is_some()
    }

    /// Without what it opens: the list it was opened from.
    fn closed(self) -> Self {
        Self {
            edit: None,
            new: None,
            reward: None,
            ..self
        }
    }

    /// What follows the `?` of the address of that list.
    fn search(&self) -> String {
        [
            ("kind", &self.kind),
            ("q", &self.q),
            ("mode", &self.mode),
            ("view", &self.view),
            ("part", &self.part),
        ]
        .into_iter()
        .filter_map(|(name, value)| {
            let value = runique::urlencoding::encode(value.as_deref()?);
            Some(format!("{name}={value}"))
        })
        .collect::<Vec<_>>()
        .join("&")
    }
}

#[derive(Deserialize)]
pub struct Segment {
    tab: Option<String>,
}

pub async fn rpg(
    Extension(engine): Extension<AEngine>,
    segment: Result<Path<Segment>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let segment = segment.ok().and_then(|Path(Segment { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    show(
        &engine,
        &visit,
        request,
        &segment.unwrap_or_default(),
        asked,
    )
    .await
}
