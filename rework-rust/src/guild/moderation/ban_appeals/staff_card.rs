//! An appeal as the staff reads it on Discord: what is known, what the member answered,
//! then what to decide it with. The bot answers the menus and the buttons.
// Bot: banAppealCard.ts.
use runique::{prelude::serde_json::Value, translation::Lang};

use super::{
    staff_message::{is_open, staff_page},
    wording::{Outcome, kind_label, state},
};
use crate::bot_texts::said;
use base_discord::{
    requests::messages::{
        Message,
        action_card::{MenuAction, MenuGroup},
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use base_writing::sent_values::{cut_text, length};
use entities_sanctions::{
    ban_appeal::Model,
    ban_appeal_sanction::{AppealItemOutcome, Model as Contested},
};

/// The others are judged on the dashboard, where they all fit.
const MOST_MENUS: usize = 4;
/// Discord refuses more than 4000 characters: the title, the menus and the buttons need
/// the rest.
const LONGEST_BODY: usize = 3300;
/// What an answer to the form keeps at least, however many there are.
const SHORTEST_ANSWER: usize = 150;
const LONGEST_NAME: usize = 100;
const LONGEST_CHOSEN: usize = 100;

/// The first `longest` characters of `text`, three of them dots when some are left out.
fn shortened(text: &str, longest: usize) -> String {
    if length(text) <= longest {
        text.to_string()
    } else {
        format!("{}...", cut_text(text, longest.saturating_sub(3)))
    }
}

fn block(name: &str, value: &str, longest: usize) -> String {
    format!("**{name}**\n{}", shortened(value, longest))
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}

// Made by hand: an `ActionCard` holds no menu of choices above its buttons.
pub(super) fn card(appeal: &Model, items: &[Contested], lang: Lang) -> Message {
    let (emoji, color, status) = state(&appeal.status, lang);
    let kind = if items.is_empty() {
        "y6_appeal_embed_ban"
    } else {
        "y6_appeal_embed_sanction"
    };
    let who = filled(&appeal.user_tag).unwrap_or(&appeal.user_id);
    let title = format!("### {emoji} {} - {who}", said(lang, kind, &[]));

    let mut body = vec![summary(appeal, &status, lang)];
    let follow_up = follow_up(appeal, items, lang);
    let taken: usize = body.iter().chain(&follow_up).map(|text| length(text)).sum();
    let left = LONGEST_BODY.saturating_sub(taken);
    body.push(answers(&appeal.data, left, lang));
    body.extend(follow_up);
    body.retain(|text| !text.is_empty());

    let id = said(lang, "y6_appeal_embed_footer", &[("id", &appeal.id)]);
    let at = appeal.created_at.and_utc().timestamp();
    let mut parts = vec![Component::text(title)];
    parts.extend(body.into_iter().map(Component::text));
    parts.push(Component::text(format!("-# {id} · <t:{at}:R>")));
    parts.extend(actions(appeal, items, lang));
    Message::components(vec![Component::container(Some(color), parts)])
}

fn summary(appeal: &Model, status: &str, lang: Lang) -> String {
    const LONGEST: usize = 500;

    let user_id = &appeal.user_id;
    let member = format!("<@{user_id}> (`{user_id}`)");
    let reason = match filled(&appeal.ban_reason) {
        Some(reason) => shortened(reason, LONGEST),
        None => said(lang, "y6_appeal_embed_no_reason", &[]),
    };
    [
        said(lang, "y6_appeal_mod_member", &[("member", &member)]),
        said(lang, "y6_appeal_embed_ban_reason", &[("reason", &reason)]),
        said(lang, "y6_appeal_embed_status", &[("status", status)]),
    ]
    .join("\n")
}

/// The sanctions contested, what was asked and answered since, and the decision.
fn follow_up(appeal: &Model, items: &[Contested], lang: Lang) -> Vec<String> {
    const LONGEST_LIST: usize = 800;
    const LONGEST_QUESTION: usize = 300;
    const LONGEST_RESPONSE: usize = 600;

    let mut blocks = Vec::new();
    if !items.is_empty() {
        let lines = items.iter().enumerate();
        let lines: Vec<String> = lines.map(|(place, item)| line(place, item, lang)).collect();
        let count = items.len().to_string();
        let name = said(lang, "y6_appeal_embed_contested", &[("count", &count)]);
        blocks.push(block(&name, &lines.join("\n"), LONGEST_LIST));
    }
    if let Some(asked) = filled(&appeal.info_request) {
        let name = said(lang, "y6_appeal_embed_info_requested", &[]);
        blocks.push(block(&name, asked, LONGEST_QUESTION));
    }
    if let Some(answer) = filled(&appeal.info_response) {
        let name = said(lang, "y6_appeal_embed_info_response", &[]);
        blocks.push(block(&name, answer, LONGEST_RESPONSE));
    }
    if let Some(why) = filled(&appeal.decision_reason) {
        let name = said(lang, "y6_appeal_embed_decision", &[]);
        let by = filled(&appeal.decided_by_tag).unwrap_or("staff");
        blocks.push(format!("{}\n- {by}", block(&name, why, LONGEST_QUESTION)));
    }
    blocks
}

/// What the member wrote in the form, each question by its identifier. The answers share
/// the `longest` characters left: the dashboard has them whole.
fn answers(data: &Value, longest: usize, lang: Lang) -> String {
    let fields = data.as_object().into_iter().flatten();
    let answers = fields.filter_map(|(key, value)| {
        let answer = match value {
            Value::Array(several) => several.iter().map(as_text).collect::<Vec<_>>().join(", "),
            value => as_text(value),
        };
        let answer = answer.trim();
        if answer.is_empty() {
            return None;
        }
        let name = key.strip_prefix("appeal_").unwrap_or(key).replace('_', " ");
        let name = match cut_text(&name, LONGEST_NAME) {
            "" => said(lang, "y6_appeal_embed_answer", &[]),
            name => name.to_string(),
        };
        Some(format!("**{name}**\n{answer}"))
    });
    let answers: Vec<String> = answers.collect();
    let share = longest / std::cmp::max(1, answers.len());
    let share = std::cmp::max(SHORTEST_ANSWER, share.saturating_sub(2));
    let answers: Vec<String> = answers.iter().map(|text| shortened(text, share)).collect();
    shortened(&answers.join("\n\n"), longest)
}

fn as_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => value.to_string(),
    }
}

fn line(place: usize, item: &Contested, lang: Lang) -> String {
    const LONGEST_REASON: usize = 180;
    const LONGEST_STATEMENT: usize = 200;

    let outcome = Outcome::of(&item.outcome);
    let kind = kind_label(item.sanction_type.db_value(), lang);
    let at = item.sanction_created_at.and_utc().timestamp();
    let gone = match item.sanction_id {
        Some(_) => String::new(),
        None => format!(" {}", said(lang, "y6_appeal_embed_gone", &[])),
    };
    let statement = match item.member_statement.as_deref() {
        Some("") | None => String::new(),
        Some(statement) => format!("\n   ↳ _{}_", cut_text(statement, LONGEST_STATEMENT)),
    };
    format!(
        "**{}.** {kind} · <t:{at}:d> · {} {}{gone}\n   {}{statement}",
        place + 1,
        outcome.emoji,
        outcome.label(lang),
        cut_text(&item.sanction_reason, LONGEST_REASON),
    )
}

fn menu(appeal_id: &str, place: usize, item: &Contested, lang: Lang) -> Component {
    let choices = [
        (AppealItemOutcome::Upheld, "y6_appeal_select_uphold"),
        (AppealItemOutcome::Archived, "y6_appeal_select_archive"),
        (AppealItemOutcome::Deleted, "y6_appeal_select_delete"),
        (AppealItemOutcome::Locked, "y6_appeal_select_lock"),
    ];
    let choices = choices.into_iter().map(|(outcome, label)| Choice {
        label: said(lang, label, &[]),
        value: outcome.db_value().to_string(),
        description: None,
        emoji: PartialEmoji::written(Outcome::of(&outcome).emoji),
        is_chosen: outcome == item.outcome,
    });
    let kind = kind_label(item.sanction_type.db_value(), lang);
    let current = Outcome::of(&item.outcome).label(lang);
    let shown = format!("{}. {kind} - {current}", place + 1);
    let asked = Asked {
        disabled: item.sanction_id.is_none(),
        ..Asked::one(
            format!("appeal_item:{appeal_id}:{}", item.id),
            cut_text(&shown, LONGEST_CHOSEN),
        )
    };
    Component::menu(Menu::of_choices(asked, choices.collect()))
}

/// The verdict on each sanction, then the appeal accepted or denied; the rest is in the
/// menu. Once decided, only the link stays.
fn actions(appeal: &Model, items: &[Contested], lang: Lang) -> Vec<Component> {
    const DASHBOARD: &str = "Dashboard";

    if !is_open(&appeal.status) {
        let link = Button::link(staff_page(), DASHBOARD);
        return Component::actions(vec![link], Vec::new())
            .into_iter()
            .collect();
    }
    let text = |key: &str| said(lang, key, &[]);
    let named = |step: &str| format!("appeal:{step}:{}", appeal.id);
    let can_ban = text("action_access_ban");
    let buttons = vec![
        Button::new(
            Style::Success,
            named("accept"),
            text("y6_appeal_button_accept"),
        ),
        Button::new(Style::Danger, named("deny"), text("y6_appeal_button_deny")),
    ];
    let others = vec![
        MenuAction::new(named("info"), text("y6_appeal_button_info")).described(can_ban.as_str()),
        MenuAction::dangerous(named("permdeny"), text("y6_appeal_button_permdeny"))
            .described(can_ban),
        MenuAction::link(staff_page(), DASHBOARD).described(text("action_access_dashboard")),
    ];
    let menus = items.iter().take(MOST_MENUS).enumerate();
    let mut rows: Vec<Component> = menus
        .map(|(place, item)| menu(&appeal.id, place, item, lang))
        .collect();
    let staff = MenuGroup::new(text("action_menu_staff"), others);
    rows.extend(Component::actions(buttons, vec![staff]));
    rows
}
