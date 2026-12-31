//! Who and what is met in the rooms without any fight: an event, a mercenary, a mentor, an
//! oracle, the fountain of the server, a toll. What can't be paid is greyed out instead of
//! refused afterwards.
use base_discord::requests::messages::components::{Component, Style};
use guild_economy::tower::climbs::Mode;
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::{
        choices::EventId,
        engine::{FOUNTAIN_HEAL, MOST_POTIONS, state::Place},
        numbers::{prices, skills::TowerSkill},
    },
};

use super::{names::TowerNames, page::Page};
use crate::home::{look::TowerLook, sheet::Sheet};

/// The least a gambler plays for.
const LEAST_STAKE: f64 = 2.0;
const USUAL_TOLL: i32 = 60;

pub(super) fn event(page: &Page<'_>, event: EventId, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    let title = seat.named("event", event.name());
    sheet.lines(&[
        format!("### {} {title}", seat.icon("rpgMap")),
        seat.event_about(event, page.level),
    ]);
    let price = prices::blacksmith(page.level);
    let bold = match event {
        EventId::BloodAltar => seat.said("tower_event_blood_altar_opt"),
        EventId::Gambler => seat.said("tower_event_gambler_opt"),
        EventId::Spring => seat.said("tower_event_spring_opt_heal"),
        EventId::Blacksmith => seat.told("tower_event_blacksmith_opt", &[("price", &price)]),
        EventId::CursedPact => seat.said("tower_event_cursed_pact_opt"),
    };
    let careful = seat.said(if event == EventId::Spring {
        "tower_event_spring_opt_potion"
    } else {
        "tower_event_leave"
    });
    let has_nothing_to_forge = climb.gear.weapon.is_none() && climb.gear.armor.is_none();
    let is_bold_refused = match event {
        EventId::Gambler => climb.gold < LEAST_STAKE,
        EventId::Blacksmith => climb.gold < price || has_nothing_to_forge,
        _ => false,
    };
    let is_careful_refused = event == EventId::Spring && climb.potions >= MOST_POTIONS;
    vec![
        Component::buttons(vec![
            page.act("e0", Style::Primary, "rpgMap", &bold)
                .disabled(is_bold_refused),
            page.act("e1", Style::Secondary, "rpgDoor", &careful)
                .disabled(is_careful_refused),
        ]),
        page.controls(),
    ]
}

pub(super) fn mercenary(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    let price = prices::mercenary(page.level);
    sheet.lines(&[
        title(page, "rpgClan", "tower_room_mercenary"),
        seat.told(
            "tower_mercenary_desc",
            &[("price", &price), ("coin", &seat.coin())],
        ),
    ]);
    let hire = seat.told("tower_btn_hire", &[("price", &price)]);
    let hire = page.act("hi", Style::Success, "rpgClan", &hire);
    vec![
        Component::buttons(vec![
            hire.disabled(climb.gold < price || climb.has_ally),
            page.go_away(),
        ]),
        page.controls(),
    ]
}

pub(super) fn mentor(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    let price = prices::mentor(page.level);
    let taught = climb.mentor.iter().filter_map(|id| {
        let mut known = climb.skill_pool.iter();
        known.find(|skill| skill.id == *id)
    });
    let taught: Vec<&TowerSkill> = taught.collect();
    let mut lines = vec![
        title(page, "rpgXp", "tower_room_mentor"),
        seat.told(
            "tower_mentor_desc",
            &[("price", &price), ("coin", &seat.coin())],
        ),
        String::new(),
    ];
    lines.extend(taught.iter().map(|skill| {
        let about = seat.skill_about(skill);
        format!("{} **{}**\n-# {about}", skill.emoji, skill.name)
    }));
    sheet.lines(&lines);
    let buttons = taught.iter().enumerate().map(|(at, skill)| {
        let code = format!("l{at}");
        page.act_with(&code, Style::Success, &skill.emoji, &skill.name)
            .disabled(climb.gold < price)
    });
    let mut buttons: Vec<_> = buttons.collect();
    buttons.push(page.go_away());
    vec![Component::buttons(buttons), page.controls()]
}

pub(super) fn oracle(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let seat = page.seat;
    let price = prices::oracle(page.level);
    let place = page.climb.map.as_ref();
    let text = if place.is_some_and(|place| place.layout.is_hidden()) {
        "tower_oracle_desc_fog"
    } else {
        "tower_oracle_desc_path"
    };
    sheet.lines(&[
        title(page, "star", "tower_room_oracle"),
        seat.told(text, &[("price", &price), ("coin", &seat.coin())]),
    ]);
    let ask = seat.told("tower_btn_oracle", &[("price", &price)]);
    let ask = page.act("re", Style::Success, "star", &ask);
    vec![
        Component::buttons(vec![ask.disabled(page.climb.gold < price), page.go_away()]),
        page.controls(),
    ]
}

pub(super) fn fountain(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    let cost = prices::fountain_drink(page.level);
    let gift = prices::fountain_gift(page.level);
    let pool = page.under_way.tower.fountain_gold();
    let percent = rounded(FOUNTAIN_HEAL * 100.0);
    sheet.lines(&[
        title(page, "rpgPotion", "tower_room_fountain"),
        seat.told(
            "tower_fountain_desc",
            &[
                ("pool", &pool),
                ("coin", &seat.coin()),
                ("percent", &percent),
                ("cost", &cost),
                ("gift", &gift),
            ],
        ),
    ]);
    let is_well = climb.hp >= page.full_health();
    // The clans have no part in the fountain: their gold would be lost there.
    let is_for_clan = page.under_way.mode() == Mode::Clan;
    let drink = seat.told("tower_btn_fountain_drink", &[("cost", &cost)]);
    let give = seat.told("tower_btn_fountain_donate", &[("gift", &gift)]);
    vec![
        Component::buttons(vec![
            page.act("dk", Style::Success, "rpgPotion", &drink)
                .disabled(f64::from(pool) < cost || is_well),
            page.act("dn", Style::Primary, "coins", &give)
                .disabled(climb.gold < gift || is_for_clan),
            page.go_away(),
        ]),
        page.controls(),
    ]
}

pub(super) fn toll(page: &Page<'_>, place: &Place, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, gold) = (page.seat, page.climb.gold);
    let room = place.layout.room(&place.pos);
    let price = room.map_or(USUAL_TOLL, |room| room.toll_gold);
    sheet.lines(&[
        title(page, "coins", "tower_room_toll"),
        seat.told(
            "tower_toll_desc",
            &[("price", &price), ("coin", &seat.coin()), ("gold", &gold)],
        ),
    ]);
    let pay = seat.told("tower_btn_toll_pay", &[("price", &price)]);
    let force = seat.said("tower_btn_toll_force");
    let back = seat.said("tower_btn_turn_back");
    vec![
        Component::buttons(vec![
            page.act("py", Style::Success, "coins", &pay)
                .disabled(gold < f64::from(price)),
            page.act("fc", Style::Danger, "rpgBoss", &force),
            page.act("ml", Style::Secondary, "rpgBack", &back),
        ]),
        page.controls(),
    ]
}

fn title(page: &Page<'_>, icon: &str, text: &str) -> String {
    format!("### {} {}", page.seat.icon(icon), page.seat.said(text))
}
