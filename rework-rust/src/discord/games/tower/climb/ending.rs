//! How a climb ended, and what leaving now would cost.
use base_discord::requests::messages::components::{Component, Style};
use discord_game_screens::{Panel, Screen, Seat, Tower, View, icons::colors};
use discord_shared::checks::failures::Failed;
use guild_economy::tower::{
    climbs::{Ending, Mode, PlayedTower, Settlement, UnderWay},
    settings::TowerRules,
};
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::tower::numbers::shards::{Outcome, kept_shards};

use super::{ENTER, LEAVE, RESUME};
use crate::{
    home::{
        look::TowerLook,
        pictures::{self, TowerPanel},
        sheet::Sheet,
    },
    rankings,
    shop::{SHOP, contents::RewardTexts},
};

struct EndScreen<'a> {
    settled: &'a Settlement,
}

/// Shows how a climb ended. A record it holds is announced here, whoever sees the screen.
pub async fn show(seat: &Seat<'_>, settled: &Settlement, note: &str) -> Result<(), Failed> {
    let shown = EndScreen { settled }.show_after(seat, note).await;
    if let Some(record) = &settled.record {
        pictures::announce(seat.db(), record).await;
    }
    shown
}

impl Screen for EndScreen<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let settled = self.settled;
        let mode = if settled.clan {
            Mode::Clan
        } else {
            Mode::Classic
        };
        let tower = PlayedTower::of_mode(seat.db(), seat.guild_id(), mode).await?;
        let rules = tower.rules();
        let (color, title) = match (settled.outcome, settled.expired) {
            (Ending::Dead, _) => (colors::COMBAT, "tower_end_dead"),
            (Ending::Left, true) => (colors::WILD, "tower_end_expired"),
            (Ending::Left, false) => (colors::WILD, "tower_end_left"),
        };
        let title = seat.said(title);
        let mut sheet = Sheet::new(color);
        sheet.lines(&lines(seat, settled, &rules, &title));
        let panel = panel(seat, settled, &rules, title);
        let looks = (rules.name, settled.floors_cleared, 0);
        sheet.picture(pictures::of_shaft(seat, looks, Some(panel)).await);
        Ok(sheet.into_view(vec![row(seat, settled)]))
    }
}

fn lines(
    seat: &Seat<'_>,
    settled: &Settlement,
    rules: &TowerRules<'_>,
    title: &str,
) -> Vec<String> {
    let title = if settled.daily {
        format!("{} · {title}", seat.said("tower_daily_title"))
    } else {
        title.to_string()
    };
    let floors = &settled.floors_cleared;
    let summary = seat.told(
        "tower_end_summary",
        &[("floors", floors), ("kills", &settled.kills)],
    );
    let mut lines = vec![
        seat.header(rules, &title),
        format!("{} {summary}", seat.icon("rpgTower")),
        if settled.clan {
            seat.said("tower_end_clan")
        } else {
            seat.told(
                "tower_end_shards",
                &[
                    ("shards", &settled.shards),
                    ("emoji", &seat.shard(rules)),
                    ("currency", &rules.currency_name),
                ],
            )
        },
    ];
    if let Some(name) = &settled.killed_by {
        let told = seat.told("tower_end_killed_by", &[("name", name)]);
        lines.push(format!("{} {told}", seat.icon("rpgBoss")));
    }
    let lost = [
        (
            "tower_end_lost_death",
            settled.lost_to_death,
            rules.death_shard_percent,
        ),
        (
            "tower_end_lost_leave",
            settled.lost_to_leave,
            rules.leave_shard_percent,
        ),
    ];
    for (text, shards, kept) in lost {
        if shards > 0.0 {
            let percent = 100 - kept;
            let told = seat.told(text, &[("shards", &shards), ("percent", &percent)]);
            lines.push(format!("-# {told}"));
        }
    }
    if settled.streak_bonus > 0.0 {
        let bonus = &settled.streak_bonus;
        let told = seat.told("tower_end_streak_bonus", &[("shards", bonus)]);
        lines.push(format!("-# {} {told}", seat.icon("rpgDaily")));
    }
    if settled.lost_to_cap > 0.0 {
        let lost = &settled.lost_to_cap;
        let told = seat.told("tower_end_lost_cap", &[("shards", lost)]);
        lines.push(format!("-# {told}"));
    }
    if settled.new_best {
        let told = seat.told("tower_end_new_best", &[("floors", floors)]);
        lines.push(format!("{} {told}", seat.icon("trophy")));
    }
    if !settled.milestones.is_empty() {
        let told = seat.said("tower_end_milestones");
        lines.push(format!("{} {told}", seat.icon("rpgDaily")));
    }
    lines.extend(settled.milestones.iter().map(|milestone| {
        let icon = seat.reward_icon(milestone);
        let name = &milestone.reward.name;
        let contents = seat.contents(milestone, rules);
        if contents.is_empty() {
            format!("{icon} **{name}**")
        } else {
            format!("{icon} **{name}** — {contents}")
        }
    }));
    lines
}

/// The same beside the tower, whose last floor is lit.
fn panel(
    seat: &Seat<'_>,
    settled: &Settlement,
    rules: &TowerRules<'_>,
    title: String,
) -> TowerPanel {
    let mut lines = vec![
        seat.told("tower_panel_floors", &[("floors", &settled.floors_cleared)]),
        seat.told("tower_panel_rooms", &[("rooms", &settled.rooms_explored)]),
        seat.told("tower_panel_kills", &[("kills", &settled.kills)]),
    ];
    if !settled.clan {
        lines.push(seat.told(
            "tower_panel_shards",
            &[
                ("shards", &settled.shards),
                ("currency", &rules.currency_name),
            ],
        ));
    }
    if let Some(name) = &settled.killed_by {
        lines.push(seat.told("tower_end_killed_by", &[("name", name)]));
    }
    lines.extend(settled.gear.iter().cloned());
    TowerPanel { title, lines }
}

fn row(seat: &Seat<'_>, settled: &Settlement) -> Component {
    let home = Tower::home_button(seat);
    if settled.clan {
        let top = rankings::clan_button(seat, Style::Primary);
        return Component::buttons(vec![top, home]);
    }
    let again = ("rpgDoor", "tower_btn_again");
    let shop = ("rpgShop", "tower_btn_shop");
    Component::buttons(vec![
        Tower::button(seat, Style::Success, again, ENTER, &[]),
        Tower::button(seat, Style::Primary, shop, SHOP, &["0"]),
        rankings::top_button(seat),
        home,
    ])
}

/// Asks before leaving, and tells what would be kept.
pub(super) struct LeaveScreen<'a> {
    pub climb: &'a UnderWay,
}

impl Screen for LeaveScreen<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let rules = self.climb.tower.rules();
        let mut sheet = Sheet::new(colors::COMBAT);
        sheet.lines(&[
            seat.header(&rules, &seat.said("tower_leave_title")),
            self.kept(seat, &rules),
        ]);
        let version = self.climb.run.version.to_string();
        let leave = ("rpgLeave", "tower_btn_leave_confirm");
        let stay = ("rpgDoor", "tower_btn_continue");
        Ok(sheet.into_view(vec![Component::buttons(vec![
            Tower::button(seat, Style::Danger, leave, LEAVE, &[&version]),
            Tower::button(seat, Style::Success, stay, RESUME, &[]),
        ])]))
    }
}

impl LeaveScreen<'_> {
    /// All of it right after a guardian, a share anywhere else.
    fn kept(&self, seat: &Seat<'_>, rules: &TowerRules<'_>) -> String {
        let climb = &self.climb.climb;
        let (floors, earned) = (&climb.floors_cleared, climb.shards);
        if self.climb.mode() == Mode::Clan {
            return seat.told("tower_leave_desc_clan", &[("floors", floors)]);
        }
        let kept = kept_shards(
            earned,
            Outcome::Left {
                kept: rules.leave_shard_percent,
                is_safe: climb.safe_leave,
            },
        );
        let text = if kept >= earned {
            "tower_leave_desc"
        } else {
            "tower_leave_desc_partial"
        };
        seat.told(
            text,
            &[
                ("kept", &kept),
                ("shards", &earned),
                ("percent", &rules.leave_shard_percent),
                ("emoji", &seat.shard(rules)),
                ("floors", floors),
            ],
        )
    }
}
