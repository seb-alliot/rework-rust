//! The tower: the climb each player does alone, and the one the clans do every
//! week. A section at a time.
mod clan;
mod header;
mod leaderboards;
mod map_editor;
mod merchant;
mod navigation;
mod overview;
mod rewards;
mod rules;
mod settings;
pub mod simulator;
mod texts;
mod upgrades;

use runique::prelude::{
    serde_json::{self, Value, to_value},
    *,
};

use self::{
    clan::{ClanBoard, ClanOverview, ClanRewards, ClanRules, ClanTower},
    header::Header,
    leaderboards::Board,
    map_editor::MapEditor,
    merchant::MerchantForm,
    navigation::{Links, Place, Section},
    overview::Overview,
    rewards::Rewards,
    rules::Rules,
    settings::Settings,
    simulator::Simulator,
    upgrades::Upgrades,
};
use super::{
    Asked, Known,
    prizes::{only_if, saved_items},
    titles::{Title, saved_titles},
};
use dashboard_frame::{
    economy::game_items::Item,
    visit::{member_visit::Visit, server_choices},
};
use guild_economy::tower;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// `/economy/tower`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tower {
    settings: Settings,
    rewards: Vec<rewards::Reward>,
    leaderboard: Vec<leaderboards::Climber>,
    stats: overview::Stats,
    limits: Limits,
    /// Those a room can hold.
    foes: Vec<map_editor::Foe>,
    /// By floor as it is drawn, then by room.
    death_map: Value,
    insights: overview::Insights,
    daily: leaderboards::Daily,
}

/// The bot's own limits.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    rewards_max: usize,
    map_size: Size,
    map_rooms_max: i64,
    floors_max: i64,
}

#[derive(Deserialize, Serialize)]
struct Size {
    min: i64,
    max: i64,
}

#[derive(Serialize)]
pub struct TowerTab<'a> {
    /// The query of the open section, in JSON: the page's script comes back to it.
    place: String,
    header: Header<'a>,
    navigation: Vec<Links>,
    /// Where the settings of both towers are written, from the bar under them all.
    saves: String,
    /// Holds `{count}`.
    unsaved: String,
    shown: Shown<'a>,
    /// What its fields need; `None` where no emoji is picked.
    emojis: Option<Emojis>,
    text: &'static Texts,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
enum Shown<'a> {
    Overview(Overview<'a>),
    Board(Board<'a>),
    Rules(Box<Rules<'a>>),
    Upgrades(Box<Upgrades<'a>>),
    Rewards(Box<Rewards<'a>>),
    Merchant(Box<MerchantForm>),
    Map(Box<MapEditor>),
    Simulator(Simulator),
    ClanOverview(ClanOverview<'a>),
    ClanBoard(ClanBoard<'a>),
    ClanRules(Box<ClanRules<'a>>),
    ClanRewards(Box<ClanRewards>),
}

/// The settings as they are saved, without the floors; `None` when they can't be read.
pub async fn saved_settings(visit: &Visit) -> Option<Value> {
    let tower = read_answer::<Tower>(tower::read(
        visit.engine(),
        visit.member.clone(),
        visit.request_to("/economy/tower"),
    ));
    to_value(tower.await?.settings).ok()
}

/// What this tab reads: the open section says what comes with the towers.
pub struct Read {
    tower: Tower,
    /// `None` when it can't be read.
    clan: Option<ClanTower>,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    titles: Vec<Title>,
    /// For the form of a reward only.
    items: Vec<Item>,
}

impl Read {
    pub async fn of(visit: &Visit, asked: &Asked) -> Option<Self> {
        let is_on = |section: Section| asked.view.as_deref() == Some(section.id());
        let has_prizes = matches!(
            asked.part.as_deref(),
            Some(rewards::SHOP | rewards::MILESTONES)
        );
        let shows_prizes = is_on(Section::Rewards) && has_prizes;
        let (tower, clan, channels, roles, titles, items) = tokio::join!(
            read_answer(tower::read(
                visit.engine(),
                visit.member.clone(),
                visit.request_to("/economy/tower")
            )),
            read_answer(tower::clan::read(visit.engine(), visit.member.clone())),
            only_if(
                is_on(Section::Rules),
                server_choices::writable_channels(visit)
            ),
            only_if(shows_prizes, server_choices::roles(visit)),
            only_if(shows_prizes, saved_titles(visit)),
            only_if(shows_prizes && asked.is_writing(), saved_items(visit)),
        );
        Some(Self {
            tower: tower?,
            clan,
            channels: channels.unwrap_or_default(),
            roles: roles.unwrap_or_default(),
            titles,
            items,
        })
    }

    fn section<'a>(&'a self, section: Section, known: &Known) -> Shown<'a> {
        let tower = &self.tower;
        match section {
            Section::Overview => Shown::Overview(Overview::of(tower, known)),
            Section::Board => Shown::Board(Board::of(tower, known)),
            Section::Rules => Shown::Rules(Box::new(Rules::of(self, known))),
            Section::Rewards => match known.asked.part.as_deref() {
                Some(rewards::SHOP) => {
                    Shown::Rewards(Box::new(Rewards::of(rewards::Kind::Shop, self, known)))
                }
                Some(rewards::MILESTONES) => {
                    Shown::Rewards(Box::new(Rewards::of(rewards::Kind::Milestone, self, known)))
                }
                Some(merchant::MERCHANT) => {
                    Shown::Merchant(Box::new(MerchantForm::of(tower, known)))
                }
                _ => Shown::Upgrades(Box::new(Upgrades::of(tower, known))),
            },
            Section::Map => Shown::Map(Box::new(MapEditor::of(None, tower, known))),
            Section::Simulator => Shown::Simulator(Simulator::of(&tower.settings, known)),
        }
    }

    fn clan_section<'a>(
        &'a self,
        clan: &'a ClanTower,
        section: Section,
        known: &Known,
    ) -> Shown<'a> {
        match section {
            Section::Board => Shown::ClanBoard(ClanBoard::of(clan, known)),
            Section::Rules => Shown::ClanRules(Box::new(ClanRules::of(clan, &self.channels))),
            Section::Rewards => Shown::ClanRewards(Box::new(ClanRewards::of(clan))),
            Section::Map => Shown::Map(Box::new(MapEditor::of(Some(clan), &self.tower, known))),
            Section::Overview | Section::Simulator => {
                Shown::ClanOverview(ClanOverview::of(clan, known))
            }
        }
    }
}

/// The query of an open section.
#[derive(Serialize)]
struct Query {
    mode: &'static str,
    view: &'static str,
}

impl<'a> TowerTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let (tower, clan) = (&read.tower, read.clan.as_ref());
        let place = Place::asked(known, clan);
        let query = Query {
            mode: if place.is_clan { "clan" } else { "solo" },
            view: place.section.id(),
        };
        let shown = match clan {
            Some(clan) if place.is_clan => read.clan_section(clan, place.section, known),
            _ => read.section(place.section, known),
        };
        let picks_emojis = known.may_manage
            && matches!(
                shown,
                Shown::Rules(_) | Shown::Upgrades(_) | Shown::Rewards(_)
            );
        Self {
            place: serde_json::to_string(&query).unwrap_or_default(),
            header: Header::of(&place, tower, clan, known),
            navigation: navigation::sections(&place, tower, clan, known.address),
            saves: format!("{}/tower-settings/save", known.home),
            unsaved: text("eco_tower_unsaved"),
            shown,
            emojis: picks_emojis.then(|| Emojis::of(known.visit.guild_id())),
            text: kept_texts(texts::TEXTS),
        }
    }
}
