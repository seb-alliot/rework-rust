//! The tower: the climb each player does alone, and the one the clans do every
//! week. A section at a time.
mod clan;
mod leaderboards;
mod map_editor;
mod merchant;
mod navigation;
mod overview;
mod rewards;
mod rules;
mod settings;
mod simulator;
mod texts;
mod upgrades;

use runique::prelude::serde_json::{Value, json, to_value};
use runique::prelude::*;

use self::{
    clan::{ClanBoard, ClanOverview, ClanRewards, ClanRules, ClanTower},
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
use super::Known;
use guild_economy::tower;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    discord::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
    },
    figures::measures::PageTab,
    page::member_visit::Visit,
    writing::translated_texts::{self, Texts, text},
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
pub struct TowerTab {
    /// The query of the open section, in JSON: the page's script comes back to it.
    place: String,
    header: Header,
    navigation: Vec<Links>,
    /// Where the settings of both towers are written, from the bar under them all.
    saves: String,
    /// Holds `{count}`.
    unsaved: String,
    shown: Shown,
    /// What its fields need; `None` where no emoji is picked.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Header {
    emoji: Vec<Piece>,
    /// Without an emoji.
    icon: &'static str,
    name: String,
    /// What it is called without a name of its own.
    usual_name: String,
    description: String,
    /// Said while it is on, and while it is off.
    states: [String; 2],
    is_on: bool,
    is_clan: bool,
    switch_label: String,
    /// Shown while the clans have their tower. Empty when it can't be read.
    towers: Vec<PageTab>,
    has_clan_tower: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
enum Shown {
    Overview(Overview),
    Board(Board),
    Rules(Box<Rules>),
    Upgrades(Box<Upgrades>),
    Rewards(Box<Rewards>),
    Merchant(Box<MerchantForm>),
    Map(Box<MapEditor>),
    Simulator(Simulator),
    ClanOverview(ClanOverview),
    ClanBoard(ClanBoard),
    ClanRules(Box<ClanRules>),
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

impl TowerTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (tower, clan) = tokio::join!(
            read_answer::<Tower>(tower::read(
                known.visit.engine(),
                known.visit.member.clone(),
                known.visit.request_to("/economy/tower")
            )),
            read_answer::<ClanTower>(tower::clan::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
        );
        let mut tower = tower?;
        // Too many to go with each change of the settings.
        let floors = std::mem::take(&mut tower.settings.floors);
        let place = Place::asked(known, clan.as_ref());
        let navigation =
            navigation::sections(&place, &tower, floors.len(), clan.as_ref(), known.address);
        let header = Header::of(&place, &tower, clan.as_ref(), known);
        let mode = if place.is_clan { "clan" } else { "solo" };
        let query = json!({ "mode": mode, "view": place.section.id() });
        let shown = match clan {
            Some(clan) if place.is_clan => clan_section(place, clan, &tower, known).await,
            clan => section(place, &tower, floors, clan.as_ref(), known).await,
        };
        let picks_emojis = known.may_manage
            && matches!(
                shown,
                Shown::Rules(_) | Shown::Upgrades(_) | Shown::Rewards(_)
            );
        Some(Self {
            place: query.to_string(),
            header,
            navigation,
            saves: format!("{}/tower-settings/save", known.home),
            unsaved: text("eco_tower_unsaved"),
            shown,
            emojis: picks_emojis.then(|| Emojis::of(known.visit.guild_id())),
            text: translated_texts::texts(texts::TEXTS),
        })
    }
}

async fn section(
    place: Place,
    tower: &Tower,
    floors: Vec<Value>,
    clan: Option<&ClanTower>,
    known: &Known<'_>,
) -> Shown {
    match place.section {
        Section::Overview => Shown::Overview(Overview::of(tower, known)),
        Section::Board => Shown::Board(Board::of(tower, known)),
        Section::Rules => Shown::Rules(Box::new(Rules::of(&tower.settings, clan, known).await)),
        Section::Rewards => match known.asked.part.as_deref() {
            Some(rewards::SHOP) => Shown::Rewards(Box::new(
                Rewards::of(rewards::Kind::Shop, tower, known).await,
            )),
            Some(rewards::MILESTONES) => Shown::Rewards(Box::new(
                Rewards::of(rewards::Kind::Milestone, tower, known).await,
            )),
            Some(merchant::MERCHANT) => Shown::Merchant(Box::new(MerchantForm::of(tower, known))),
            _ => Shown::Upgrades(Box::new(Upgrades::of(tower, known))),
        },
        Section::Map => Shown::Map(Box::new(MapEditor::of(
            floors,
            &tower.settings.floors_after,
            false,
            tower,
            known,
        ))),
        Section::Simulator => Shown::Simulator(Simulator::of(&tower.settings, known)),
    }
}

async fn clan_section(
    place: Place,
    mut clan: ClanTower,
    tower: &Tower,
    known: &Known<'_>,
) -> Shown {
    match place.section {
        Section::Board => Shown::ClanBoard(ClanBoard::of(&clan, known)),
        Section::Rules => Shown::ClanRules(Box::new(ClanRules::of(&clan, known).await)),
        Section::Rewards => Shown::ClanRewards(Box::new(ClanRewards::of(&clan))),
        Section::Map => {
            let floors = std::mem::take(&mut clan.settings.floors);
            Shown::Map(Box::new(MapEditor::of(
                floors,
                &clan.settings.floors_after,
                true,
                tower,
                known,
            )))
        }
        Section::Overview | Section::Simulator => {
            Shown::ClanOverview(ClanOverview::of(&clan, known))
        }
    }
}

impl Header {
    fn of(place: &Place, tower: &Tower, clan: Option<&ClanTower>, known: &Known) -> Self {
        let towers = navigation::towers(place, clan, known.address);
        let has_clan_tower = clan.is_some_and(|clan| clan.settings.enabled);
        if let Some(clan) = clan.filter(|_| place.is_clan) {
            return Self {
                emoji: Vec::new(),
                icon: "users",
                name: or_text(&clan.settings.name, "eco_clan_tower_title"),
                usual_name: text("eco_clan_tower_title"),
                description: text("eco_clan_tower_short_desc"),
                states: ["eco_tower_daily_on", "eco_tower_daily_off"].map(text),
                is_on: clan.settings.enabled,
                is_clan: true,
                switch_label: text("eco_clan_tower_title"),
                towers,
                has_clan_tower,
            };
        }
        let settings = &tower.settings;
        Self {
            emoji: pieces(&settings.emoji),
            icon: "building",
            name: or_text(&settings.name, "eco_tower_title"),
            usual_name: text("eco_tower_title"),
            description: text("eco_tower_short_desc"),
            states: ["eco_tower_open", "eco_tower_closed"].map(text),
            is_on: settings.enabled,
            is_clan: false,
            switch_label: text("eco_tower_toggle_aria"),
            towers,
            has_clan_tower,
        }
    }
}

fn or_text(value: &str, usual: &str) -> String {
    if value.is_empty() {
        text(usual)
    } else {
        value.to_owned()
    }
}
