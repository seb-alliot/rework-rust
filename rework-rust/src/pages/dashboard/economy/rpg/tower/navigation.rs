//! The sections of the tower, each at its own address.
use runique::prelude::*;

use super::{Tower, clan::ClanTower, rewards};
use crate::pages::dashboard::{
    economy::rpg::Known,
    shared::{measures::PageTab, translated_texts::text},
};

/// The value of `?mode=` for the tower of the clans.
const CLAN: &str = "clan";

#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    Overview,
    Board,
    Rules,
    Rewards,
    Map,
    Simulator,
}

/// Where the member is.
#[derive(Clone, Copy)]
pub struct Place {
    pub section: Section,
    pub is_clan: bool,
}

/// Links under a name, as `rpg_tower_parts` of `components/rpg/tower/shared.html`
/// takes them.
#[derive(Serialize)]
pub struct Links {
    label: String,
    links: Vec<Link>,
}

#[derive(Serialize)]
pub struct Link {
    label: String,
    icon: &'static str,
    href: String,
    /// `0`: not shown.
    count: usize,
    is_open: bool,
}

impl Section {
    const ALL: [Self; 6] = [
        Self::Overview,
        Self::Board,
        Self::Rules,
        Self::Rewards,
        Self::Map,
        Self::Simulator,
    ];

    /// Its value in `?view=`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Board => "board",
            Self::Rules => "rules",
            Self::Rewards => "rewards",
            Self::Map => "map",
            Self::Simulator => "lab",
        }
    }

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Overview => ("eco_tower_nav_overview", "layout-grid"),
            Self::Board => ("eco_tower_tab_leaderboard", "crown"),
            Self::Rules => ("eco_tower_nav_rules", "settings"),
            Self::Rewards => ("eco_tower_nav_rewards", "star"),
            Self::Map => ("eco_tower_tab_map", "map-pin"),
            Self::Simulator => ("eco_tower_tab_simulation", "flask-conical"),
        }
    }

    /// The address of the section, without what it opens.
    pub fn at(self, address: &str, is_clan: bool) -> String {
        let mode = if is_clan { "mode=clan&" } else { "" };
        format!("{address}?{mode}view={}", self.id())
    }
}

impl Place {
    /// The tower of the clans is only there while it is on.
    pub fn asked(known: &Known, clan: Option<&ClanTower>) -> Self {
        let asked = known.asked;
        let is_clan =
            asked.mode.as_deref() == Some(CLAN) && clan.is_some_and(|clan| clan.settings.enabled);
        let view = asked.view.as_deref();
        let section = Section::ALL
            .into_iter()
            .find(|section| Some(section.id()) == view)
            .filter(|section| !(is_clan && *section == Section::Simulator))
            .unwrap_or(Section::Overview);
        Self { section, is_clan }
    }
}

/// The two towers, or nothing while there is only one.
pub fn towers(place: &Place, clan: Option<&ClanTower>, address: &str) -> Vec<PageTab> {
    if !clan.is_some_and(|clan| clan.settings.enabled) {
        return Vec::new();
    }
    let tab = |label, icon, is_clan| PageTab {
        label: text(label),
        icon,
        href: place.section.at(address, is_clan),
        active: place.is_clan == is_clan,
    };
    vec![
        tab("eco_tower_mode_solo", "building", false),
        tab("eco_tower_tab_clan", "users", true),
    ]
}

pub fn sections(
    place: &Place,
    tower: &Tower,
    floors: usize,
    clan: Option<&ClanTower>,
    address: &str,
) -> Vec<Links> {
    let clan = clan.filter(|_| place.is_clan);
    let link = |section: Section| {
        let (label, icon) = section.label();
        Link {
            label: text(label),
            icon,
            href: section.at(address, place.is_clan),
            count: match (section, clan) {
                (Section::Rewards, None) => tower.settings.upgrades.len() + tower.rewards.len(),
                (Section::Map, None) => floors,
                (Section::Map, Some(clan)) => clan.settings.floors.len(),
                _ => 0,
            },
            is_open: section == place.section,
        }
    };
    let group = |label, sections: &[Section]| Links {
        label: text(label),
        links: sections.iter().copied().map(link).collect(),
    };
    let mut groups = vec![
        group("eco_tower_nav_follow", &[Section::Overview, Section::Board]),
        group(
            "eco_tower_nav_configure",
            &[Section::Rules, Section::Rewards, Section::Map],
        ),
    ];
    if clan.is_none() {
        groups.push(group("eco_tower_nav_test", &[Section::Simulator]));
    }
    groups
}

/// The parts of the rewards; `open`: the value of `?part=`.
pub fn reward_parts(open: &str, tower: &Tower, address: &str) -> Links {
    let of_kind = |kind: rewards::Kind| {
        let is_it = |reward: &&rewards::Reward| reward.kind == kind.id();
        tower.rewards.iter().filter(is_it).count()
    };
    let link = |part: &str, label, icon, count| Link {
        label: text(label),
        icon,
        href: reward_part(address, part),
        count,
        is_open: part == open,
    };
    Links {
        label: text("eco_tower_nav_rewards"),
        links: vec![
            link(
                super::upgrades::UPGRADES,
                "eco_tower_tab_upgrades",
                "arrow-up-circle",
                tower.settings.upgrades.len(),
            ),
            link(
                rewards::SHOP,
                "eco_tower_tab_shop",
                "shopping-cart",
                of_kind(rewards::Kind::Shop),
            ),
            link(
                rewards::MILESTONES,
                "eco_tower_tab_milestones",
                "bookmark",
                of_kind(rewards::Kind::Milestone),
            ),
            link(
                super::merchant::MERCHANT,
                "eco_tower_tab_merchant",
                "coins",
                0,
            ),
        ],
    }
}

pub fn reward_part(address: &str, part: &str) -> String {
    format!("{}&part={part}", Section::Rewards.at(address, false))
}
