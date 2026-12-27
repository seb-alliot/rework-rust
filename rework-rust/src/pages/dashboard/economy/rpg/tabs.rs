//! What each tab reads, and what it shows of it.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use super::{Asked, Tab, page_content::Known};
use crate::{
    adventures::{self, AdventuresTab},
    bestiary::{self, BestiaryTab},
    dungeons::{self, DungeonsTab},
    fishing::{self, FishingTab},
    guilds::{self, GuildsTab},
    quests::{self, QuestsTab},
    raid::{self, RaidTab},
    recipes::{self, RecipesTab},
    rules::RulesTab,
    titles::{self, TitlesTab},
    tower::{self, TowerTab},
};
use dashboard_frame::visit::member_visit::Visit;

/// `None` when the bot doesn't answer.
pub(super) enum Read {
    Recipes(Option<recipes::Read>),
    Bestiary(Option<bestiary::Read>),
    Dungeons(Option<dungeons::Read>),
    Tower(Option<Box<tower::Read>>),
    Fishing(Option<fishing::Read>),
    Raid(Option<raid::Read>),
    Quests(Option<quests::Read>),
    Titles(Option<titles::Read>),
    Adventures(Option<adventures::Read>),
    Guilds(Option<guilds::Read>),
    /// In the settings of the game, which every tab reads.
    Rules,
}

/// The same, as the page writes it.
#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
pub(super) enum Shown<'a> {
    Recipes(Option<Box<RecipesTab<'a>>>),
    Bestiary(Option<Box<BestiaryTab<'a>>>),
    Dungeons(Option<Box<DungeonsTab<'a>>>),
    Tower(Option<Box<TowerTab<'a>>>),
    Fishing(Option<Box<FishingTab<'a>>>),
    Raid(Option<Box<RaidTab<'a>>>),
    Quests(Option<Box<QuestsTab<'a>>>),
    Titles(Option<Box<TitlesTab<'a>>>),
    Adventures(Option<Box<AdventuresTab<'a>>>),
    Guilds(Option<Box<GuildsTab<'a>>>),
    Rules(Box<RulesTab>),
}

impl Read {
    /// What `tab` holds, and what the form `asked` picks from.
    pub(super) async fn of(tab: Tab, visit: &Visit, asked: &Asked) -> Self {
        match tab {
            Tab::Recipes => Self::Recipes(recipes::Read::of(visit).await),
            Tab::Bestiary => Self::Bestiary(bestiary::Read::of(visit, asked).await),
            Tab::Dungeons => Self::Dungeons(dungeons::Read::of(visit, asked).await),
            Tab::Tower => Self::Tower(tower::Read::of(visit, asked).await.map(Box::new)),
            Tab::Fishing => Self::Fishing(fishing::Read::of(visit, asked).await),
            Tab::Raid => Self::Raid(raid::Read::of(visit).await),
            Tab::Quests => Self::Quests(quests::Read::of(visit).await),
            Tab::Titles => Self::Titles(titles::Read::of(visit).await),
            Tab::Adventures => Self::Adventures(adventures::Read::of(visit).await),
            Tab::Guilds => Self::Guilds(guilds::Read::of(visit).await),
            Tab::Rules => Self::Rules,
        }
    }

    pub(super) fn shown<'a>(&'a self, known: &Known<'a>) -> Shown<'a> {
        match self {
            Self::Recipes(read) => Shown::Recipes(boxed(read, |read| RecipesTab::of(read, known))),
            Self::Bestiary(read) => {
                Shown::Bestiary(boxed(read, |read| BestiaryTab::of(read, known)))
            }
            Self::Dungeons(read) => {
                Shown::Dungeons(boxed(read, |read| DungeonsTab::of(read, known)))
            }
            Self::Tower(read) => Shown::Tower(boxed(read, |read| TowerTab::of(read, known))),
            Self::Fishing(read) => Shown::Fishing(boxed(read, |read| FishingTab::of(read, known))),
            Self::Raid(read) => Shown::Raid(boxed(read, |read| RaidTab::of(read, known))),
            Self::Quests(read) => Shown::Quests(boxed(read, |read| QuestsTab::of(read, known))),
            Self::Titles(read) => Shown::Titles(boxed(read, |read| TitlesTab::of(read, known))),
            Self::Adventures(read) => {
                Shown::Adventures(boxed(read, |read| AdventuresTab::of(read, known)))
            }
            Self::Guilds(read) => Shown::Guilds(boxed(read, |read| GuildsTab::of(read, known))),
            Self::Rules => Shown::Rules(Box::new(RulesTab::of(known))),
        }
    }

    /// The form alone, for one more of its lines; `None` when there is none.
    pub(super) fn form(&self, known: &Known) -> Option<Value> {
        match self {
            Self::Recipes(Some(read)) => as_json(read.form(known)?),
            Self::Bestiary(Some(read)) => as_json(read.form(known)?),
            Self::Dungeons(Some(read)) => as_json(read.form(known)?),
            Self::Adventures(Some(read)) => as_json(read.form(known)?),
            _ => None,
        }
    }
}

fn boxed<'a, R, T>(read: &'a Option<R>, shown: impl FnOnce(&'a R) -> T) -> Option<Box<T>> {
    read.as_ref().map(|read| Box::new(shown(read)))
}

fn as_json(form: impl Serialize) -> Option<Value> {
    serde_json::to_value(form).ok()
}
