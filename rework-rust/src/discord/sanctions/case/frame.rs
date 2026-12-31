//! What every section of a case has: who it is about and the tabs above, the buttons under.
// Bot: memberCaseService.ts, `addCaseHeader` and `addCaseFooter`.
use base_discord::requests::messages::components::{Accessory, Button, Component, Style, Text};

use super::{Section, page_of, read::Case};
use crate::form::ASKED;

/// The colour of a case whose member is banned.
pub const BANNED: u32 = 0xd6_2828;

pub fn head(case: &Case, active: Section, shows_banner: bool) -> Vec<Component> {
    let ink = &case.ink;
    let (user_id, username) = (&case.user_id, case.username());
    let (status, emoji) = if case.member.is_some() {
        ("y4_memberCase_status_member", "success")
    } else if case.is_banned {
        ("y4_memberCase_status_banned", "ban")
    } else {
        ("y4_memberCase_status_former", "error")
    };
    let status = ink.say(status, &[("emoji", &ink.icon(emoji))]);
    let who = format!(
        "### {} {}\n<@{user_id}> (`{username}`)\n{status}",
        ink.icon("moderation"),
        case.shown_name(),
    );
    let mut parts = vec![beside_picture(who, case.avatar())];
    if shows_banner {
        parts.extend(case.banner().map(|banner| Component::gallery([banner])));
    }
    parts.push(Component::separator(true));
    parts.push(tabs(case, active));
    parts.push(Component::wide_separator());
    parts
}

pub fn beside_picture(text: String, picture: Option<String>) -> Component {
    match picture {
        Some(url) => Component::section(vec![Text::new(text)], Accessory::thumbnail(url)),
        None => Component::text(text),
    }
}

/// The tab already open reads the case again.
fn tabs(case: &Case, active: Section) -> Component {
    let tab = |section: Section| {
        let (label, emoji) = section.tab();
        let style = if section == active {
            Style::Primary
        } else {
            Style::Secondary
        };
        let id = format!("case:refresh:{}:{}:0", case.user_id, section.name());
        Button::new(style, id, case.ink.say(label, &[])).with_emoji(&case.ink.icon(emoji))
    };
    Component::buttons(Section::ALL.map(tab).into())
}

pub fn identifier(case: &Case) -> Component {
    Component::text(format!("-# `ID` `{}`", case.user_id))
}

pub fn foot(case: &Case, active: Section) -> Vec<Component> {
    let mut parts = vec![Component::wide_separator()];
    if active == Section::Summary {
        parts.push(quick_sanctions(case));
    }
    let (ink, user_id) = (&case.ink, &case.user_id);
    let mut buttons = Vec::with_capacity(4);
    if active == Section::Sanctions {
        let turn = |action: &str, label: &str, is_disabled: bool| {
            let id = format!("case:{action}:{user_id}:{}:{}", active.name(), case.page);
            Button::new(Style::Secondary, id, ink.say(label, &[])).disabled(is_disabled)
        };
        let is_last = case.page + 1 >= case.pages;
        buttons.push(turn("prev", "y4_memberCase_prev", case.page == 0));
        buttons.push(turn("next", "y4_memberCase_next", is_last));
    }
    buttons.push(Button::link(page_of(user_id), "Dashboard").with_emoji(&ink.icon("link")));
    let close = ink.say("y4_memberCase_close", &[]);
    buttons.push(Button::new(
        Style::Danger,
        format!("case:close:{user_id}"),
        close,
    ));
    parts.push(Component::buttons(buttons));
    parts
}

fn quick_sanctions(case: &Case) -> Component {
    let given = [
        ("warn", "Warn", "warning", Style::Secondary),
        ("timeout", "Timeout", "mute", Style::Secondary),
        ("kick", "Kick", "kick", Style::Secondary),
        ("ban", "Ban", "ban", Style::Danger),
    ];
    let buttons = given.map(|(kind, label, emoji, style)| {
        let id = format!("{ASKED}{}:{kind}", case.user_id);
        Button::new(style, id, label).with_emoji(&case.ink.icon(emoji))
    });
    Component::buttons(buttons.into())
}
