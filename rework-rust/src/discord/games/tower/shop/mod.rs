//! The shop of the Tower, where shards buy upgrades for every climb and rewards for the
//! character.
mod articles;
pub mod contents;

use base_discord::requests::messages::components::{Button, Component, Style};
use base_writing::format::grouped_number;
use discord_game_screens::{Panel, Route, Screen, Seat, Tower, View, icons::colors};
use discord_shared::checks::failures::Failed;
use guild_economy::tower::{
    climbs::PlayedTower,
    purchases::{Article, OnSale, Shop, buy_reward, buy_upgrade},
    settings::TowerRules,
};
use guild_progression::{players::Playing, refusals::Stopped};

use self::contents::RewardTexts;
use crate::home::{current, look::TowerLook, sheet::Sheet};

/// Upgrades and rewards together: an article is a section, which counts for three of the
/// forty parts of a message.
const ON_A_PAGE: usize = 6;

pub const SHOP: &str = "shop";
const BUY: &str = "buy";
const UPGRADE: &str = "upg";
const CLOSED: &str = "tower_refused_disabled";

/// `false` for a button that isn't about the shop.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    let (done, page) = match route.action {
        SHOP => (Ok(String::new()), route.number(0)),
        BUY => {
            let id = route.part(0).unwrap_or_default();
            (bought(seat, id).await, route.number(1))
        }
        UPGRADE => {
            let id = route.part(0).unwrap_or_default();
            (upgraded(seat, id).await, route.number(1))
        }
        _ => return Ok(false),
    };
    let note = match done {
        Ok(note) => note,
        // Bot: any refusal led back to the first screen of the Tower.
        Err(Stopped::Refused(why)) if why.text != CLOSED => current::refusal(seat, &why).await,
        Err(why) => {
            current::show_refused(seat, why).await?;
            return Ok(true);
        }
    };
    ShopScreen { page }.show_after(seat, &note).await?;
    Ok(true)
}

async fn bought(seat: &Seat<'_>, reward_id: &str) -> Result<String, Stopped> {
    let (reward, gain) = buy_reward(seat, reward_id).await?;
    // Bot: only the emoji the server chose was told.
    let icon = seat.icon_or(&reward.emoji, "rpgDaily");
    let name = &reward.name;
    Ok(match gain {
        // The only place where the one drawn at random is told.
        Some(gain) => seat.told(
            "tower_shop_bought_stat",
            &[
                ("emoji", &icon),
                ("name", name),
                ("stat", &seat.stat_gained(gain)),
            ],
        ),
        None => seat.told("tower_shop_bought", &[("emoji", &icon), ("name", name)]),
    })
}

async fn upgraded(seat: &Seat<'_>, id: &str) -> Result<String, Stopped> {
    let (upgrade, level) = buy_upgrade(seat, id).await?;
    let name = articles::upgrade_name(seat, &upgrade);
    Ok(seat.told("tower_shop_upgraded", &[("name", &name), ("level", &level)]))
}

/// The first page is zero.
pub struct ShopScreen {
    pub page: i32,
}

/// What a page shows: the upgrades come first, then the rewards.
struct Shown<'a> {
    upgrades: &'a [OnSale],
    articles: &'a [Article],
    number: usize,
    count: usize,
}

impl<'a> Shown<'a> {
    fn of(shop: &'a Shop, asked: i32) -> Self {
        let upgrades = shop.upgrades.len();
        let count = (upgrades + shop.articles.len()).div_ceil(ON_A_PAGE);
        let count = Ord::max(1, count);
        let number = Ord::min(usize::try_from(asked).unwrap_or(0), count - 1);
        let (from, to) = (number * ON_A_PAGE, (number + 1) * ON_A_PAGE);
        let within = |place: usize, length: usize| Ord::min(place, length);
        let rewards = shop.articles.len();
        let (first, last) = (from.saturating_sub(upgrades), to.saturating_sub(upgrades));
        Self {
            upgrades: &shop.upgrades[within(from, upgrades)..within(to, upgrades)],
            articles: &shop.articles[within(first, rewards)..within(last, rewards)],
            number,
            count,
        }
    }
}

impl Screen for ShopScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let tower = PlayedTower::of_server(seat.db(), seat.guild_id()).await?;
        let shop = Shop::of(seat, &tower).await?;
        let rules = tower.rules();
        let shown = Shown::of(&shop, self.page);

        let mut sheet = Sheet::new(colors::TRADE);
        // Bot: written as in French, whatever the language of the server.
        let balance = grouped_number(shop.climber.shards.into(), "fr");
        sheet.lines(&[
            seat.header(&rules, &seat.said("tower_shop_title")),
            seat.told(
                "tower_shop_balance",
                &[
                    ("shards", &balance),
                    ("emoji", &seat.shard(&rules)),
                    ("currency", &rules.currency_name),
                ],
            ),
        ]);
        sheet.separator();
        let counter = articles::Counter::of(seat, &rules, shop.climber.shards, shown.number);
        if !shown.upgrades.is_empty() {
            let title = seat.said("tower_shop_upgrades_title");
            let hint = seat.said("tower_shop_upgrades_hint");
            sheet.text(&format!("### {title}\n-# {hint}"));
        }
        for upgrade in shown.upgrades {
            counter.upgrade(upgrade, &mut sheet);
        }
        // The rewards start on the page where the upgrades end.
        let has_none = shop.articles.is_empty() && shown.number + 1 == shown.count;
        if !shown.articles.is_empty() || has_none {
            if !shown.upgrades.is_empty() {
                sheet.separator();
            }
            sheet.text(&format!("### {}", seat.said("tower_shop_rewards_title")));
        }
        if has_none {
            sheet.text(&format!("*{}*", seat.said("tower_shop_empty")));
        }
        for article in shown.articles {
            counter.article(article, &mut sheet);
        }
        milestones(seat, &shop, &rules, &mut sheet);
        Ok(sheet.into_view(vec![pages_row(seat, &shown)]))
    }
}

/// The next milestones, in the room the articles left.
fn milestones(seat: &Seat<'_>, shop: &Shop, rules: &TowerRules<'_>, sheet: &mut Sheet) {
    if shop.milestones.is_empty() {
        return;
    }
    sheet.separator();
    let mut lines = vec![format!("### {}", seat.said("tower_shop_milestones_title"))];
    lines.extend(shop.milestones.iter().map(|milestone| {
        let reward = &milestone.reward;
        let line = seat.told(
            "tower_shop_milestone_line",
            &[
                ("emoji", &seat.reward_icon(milestone)),
                ("name", &reward.name),
                ("floor", &reward.floor),
            ],
        );
        let contents = seat.contents(milestone, rules);
        if contents.is_empty() {
            line
        } else {
            format!("{line}\n-# {contents}")
        }
    }));
    sheet.lines(&lines);
}

fn pages_row(seat: &Seat<'_>, shown: &Shown<'_>) -> Component {
    let mut buttons: Vec<Button> = Vec::with_capacity(3);
    if shown.count > 1 {
        let turn = |page: usize, looks: (&str, &str), more: &[&str]| {
            let page = page.to_string();
            let rest = [&[page.as_str()][..], more].concat();
            Tower::button(seat, Style::Secondary, looks, SHOP, &rest)
        };
        let before = turn(
            shown.number.saturating_sub(1),
            ("rpgPrev", "rpg_shop_prev"),
            &[],
        );
        // Two buttons of a message can't have the same name.
        let after = turn(shown.number + 1, ("rpgNext", "rpg_shop_next"), &["n"]);
        buttons.push(before.disabled(shown.number == 0));
        buttons.push(after.disabled(shown.number + 1 >= shown.count));
    }
    buttons.push(Tower::home_button(seat));
    Component::buttons(buttons)
}
