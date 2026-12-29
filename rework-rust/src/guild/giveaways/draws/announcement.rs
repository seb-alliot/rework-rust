//! The messages of a draw: its announcement while it runs and once it is over, and
//! what the server chose to say of the result.

use super::{look::Look, mentions, shown_conditions};
use crate::entry_conditions::usable;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use entities_community_life::giveaway::Model;

// What Discord takes.
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_FOOTER: usize = 2048;
const LONGEST_MESSAGE: usize = 2000;
const LONGEST_LABEL: usize = 80;
/// `#5865F2`, for a colour that can't be read.
const USUAL_COLOR: u32 = 0x58_65_F2;

/// What the texts of the server name between braces, besides the draw itself.
#[derive(Default)]
struct Named<'a> {
    winners: &'a str,
    server: &'a str,
    description: &'a str,
    rewards: &'a str,
    roles: &'a str,
}

/// How a draw that is over is told.
pub(super) struct Over<'a> {
    /// The setting of its colour.
    pub color: &'static str,
    /// What its winners are called: a text of the bot.
    pub label: &'static str,
    pub winners: &'a str,
    /// Its buttons.
    pub buttons: Vec<Button>,
}

fn entrants(draw: &Model) -> usize {
    draw.participants.as_ref().map_or(0, Vec::len)
}

/// `template` of the server, with what it names.
fn filled(template: &str, draw: &Model, named: &Named) -> String {
    let count = draw.winner_count.to_string();
    let entrants = entrants(draw).to_string();
    let host = draw.created_by_id.as_deref();
    let host = host.map_or_else(String::new, |host| format!("<@{host}>"));
    let ends = draw.ends_at.and_utc().timestamp();
    let (ends_at, ends_in) = (format!("<t:{ends}:f>"), format!("<t:{ends}:R>"));
    let values = [
        ("{id}", draw.id.as_str()),
        ("{prize}", &draw.prize),
        ("{lot}", &draw.prize),
        ("{winnerCount}", &count),
        ("{gagnants}", &count),
        ("{participants}", &entrants),
        ("{winners}", named.winners),
        ("{description}", named.description),
        ("{bonus}", named.rewards),
        ("{bonusRoles}", named.roles),
        ("{host}", &host),
        ("{organisateur}", &host),
        ("{server}", named.server),
        ("{serveur}", named.server),
        ("{endsAt}", &ends_at),
        ("{endsRelative}", &ends_in),
        ("{minAccountAgeDays}", "0"),
        ("{minMemberAgeDays}", "0"),
        ("{minLevel}", "0"),
    ];
    values
        .iter()
        .fold(template.to_string(), |text, (name, value)| {
            if text.contains(name) {
                text.replace(name, value)
            } else {
                text
            }
        })
}

/// What the draw gives on top of its prize, and whether the staff has its word.
fn rewards(draw: &Model, look: &Look) -> String {
    let labels = look.labels();
    let mut lines = String::new();
    if draw.rpg_coins > 0 {
        lines.push_str(&format!("\n**{}** +{}", labels.coins, draw.rpg_coins));
    }
    if draw.rpg_xp > 0 {
        lines.push_str(&format!("\n**{}** +{}", labels.xp, draw.rpg_xp));
    }
    if !look.item.is_empty() {
        lines.push_str(&format!("\n**{}** {}", labels.item, look.item));
    }
    if draw.need_validation {
        lines.push_str(&format!("\n*{}*", labels.validation));
    }
    if lines.is_empty() {
        return lines;
    }
    format!("\n**{}**{lines}\n", labels.rewards_title)
}

/// The roles with more chances, the most favoured first. They are written as mentions,
/// which notify nobody here.
fn favoured_roles(look: &Look) -> String {
    if !look.names_roles || look.extra_chances.is_empty() {
        return String::new();
    }
    let mut roles: Vec<&(String, i64)> = look.extra_chances.iter().collect();
    roles.sort_by_key(|(_, weight)| std::cmp::Reverse(*weight));
    let lines: Vec<String> = roles
        .iter()
        .map(|(role_id, weight)| format!("<@&{role_id}> ×{weight}"))
        .collect();
    let title = look.labels().bonus_roles_title;
    format!("\n**{title}**\n{}\n", lines.join("\n"))
}

fn own_text(draw: &Model) -> String {
    let text = draw.description.as_deref().filter(|text| !text.is_empty());
    text.map_or_else(String::new, |text| format!("{text}\n\n"))
}

fn embed(draw: &Model, look: &Look, description: &str, color: &str, winners: &str) -> Embed {
    let (own_text, rewards) = (own_text(draw), rewards(draw, look));
    let named = Named {
        winners,
        description: &own_text,
        rewards: &rewards,
        ..Named::default()
    };
    let title = filled(look.text("titleTemplate"), draw, &named);
    let footer = filled(look.text("footerTemplate"), draw, &named);
    let color = look.text(color).trim_start_matches('#');
    let picture = |key| Some(look.text(key).to_string()).filter(|url| !url.is_empty());
    Embed {
        title: cut_text(&title, LONGEST_TITLE).to_string(),
        description: Some(cut_text(description, LONGEST_DESCRIPTION).to_string()),
        color: u32::from_str_radix(color, 16).unwrap_or(USUAL_COLOR),
        footer: Some(cut_text(&footer, LONGEST_FOOTER).to_string()),
        thumbnail: picture("thumbnailUrl"),
        image: picture("imageUrl"),
        ..Embed::default()
    }
}

/// A button with the emoji of the server's own, when Discord knows it.
fn with_own_emoji(button: Button, look: &Look) -> Button {
    match look.text("joinButtonEmoji") {
        "" => button,
        emoji => button.with_emoji(emoji),
    }
}

/// `label`, followed by how many entered when the server shows it.
fn counted_label(label: &str, draw: &Model, look: &Look) -> String {
    if !look.counts_entrants {
        return label.to_string();
    }
    let count = format!(" ({})", entrants(draw));
    format!("{}{count}", cut_text(label, LONGEST_LABEL - count.len()))
}

/// The button that lists those who entered, for a server that offers it.
fn list_button(draw: &Model, look: &Look) -> Option<Button> {
    look.lists_entrants.then(|| {
        let label = look.lang.get("bot.gvw_list_button");
        Button::new(
            Style::Secondary,
            format!("giveaway_list:{}", draw.id),
            label,
        )
    })
}

/// The announcement of a draw still open.
pub(super) fn open(draw: &Model, look: &Look) -> Message {
    let roles = favoured_roles(look);
    let (own_text, rewards) = (own_text(draw), rewards(draw, look));
    let named = Named {
        description: &own_text,
        rewards: &rewards,
        roles: &roles,
        ..Named::default()
    };
    let template = look.text("descriptionTemplate");
    let mut description = filled(template, draw, &named);
    // A text of the server that leaves no place for them: they follow it.
    if !roles.is_empty() && !template.contains("{bonusRoles}") {
        description.push('\n');
        description.push_str(&roles);
    }
    let conditions = draw.conditions.as_ref().map(usable).unwrap_or_default();
    let listed = shown_conditions::listed(&conditions, look.lang);
    if !listed.is_empty() {
        description.push_str("\n\n");
        description.push_str(&listed);
    }

    let style = match look.text("joinButtonStyle") {
        "SECONDARY" => Style::Secondary,
        "SUCCESS" => Style::Success,
        "DANGER" => Style::Danger,
        _ => Style::Primary,
    };
    let join = format!("giveaway_join:{}", draw.id);
    let label = counted_label(look.text("joinButtonLabel"), draw, look);
    let join = Button::new(style, join, label);
    let mut buttons = vec![with_own_emoji(join, look)];
    // With conditions, a member may check them without entering.
    if !conditions.is_empty() {
        let label = look.lang.get("bot.gvw_check_button");
        let check = format!("giveaway_check:{}", draw.id);
        buttons.push(Button::new(Style::Secondary, check, label));
    }
    buttons.extend(list_button(draw, look));
    Message::embed(embed(draw, look, &description, "embedColorActive", ""))
        .with_components(vec![Component::buttons(buttons)])
}

/// The announcement of a draw that is over.
pub(super) fn over(draw: &Model, look: &Look, told: Over) -> Message {
    let bold = |key: &str| {
        let label = look.lang.get(key);
        // French puts a space before a colon.
        let space = if look.french { " " } else { "" };
        format!("**{label}{space}:**")
    };
    let description = format!(
        "{}{} {}\n{} {}",
        own_text(draw),
        bold(told.label),
        told.winners,
        bold("bot.gvw_label_participants"),
        entrants(draw)
    );
    Message::embed(embed(draw, look, &description, told.color, told.winners))
        .with_components(vec![Component::buttons(told.buttons)])
}

/// The button that enters no more, which keeps the emoji of the draw, and the list of
/// those who entered.
pub(super) fn ended_buttons(draw: &Model, look: &Look) -> Vec<Button> {
    let label = counted_label(&look.lang.get("bot.gvw_btn_ended"), draw, look);
    let button = format!("giveaway_ended:{}", draw.id);
    let ended = with_own_emoji(Button::new(Style::Secondary, button, label), look);
    let mut buttons = vec![ended.disabled(true)];
    buttons.extend(list_button(draw, look));
    buttons
}

/// The buttons the staff accepts the winners with, or has others drawn, and the list of
/// those who entered.
pub(super) fn decision_buttons(draw: &Model, look: &Look, accept: &str) -> Vec<Button> {
    let button = |style, does: &str, label: &str| {
        let label = look.lang.get(label);
        Button::new(style, format!("giveaway_val_{does}:{}", draw.id), label)
    };
    let mut buttons = vec![
        button(Style::Success, "approve", accept),
        button(Style::Danger, "reroll", "bot.gvw_btn_reroll"),
    ];
    buttons.extend(list_button(draw, look));
    buttons
}

/// What the server says of the result; `None` when it says nothing.
pub(super) fn result(
    draw: &Model,
    look: &Look,
    winners: &[String],
    server: &str,
) -> Option<String> {
    let (template, named_winners) = if winners.is_empty() {
        let nobody = look.lang.get("bot.gvw_no_entrant").into_owned();
        ("announceNoWinnerTemplate", nobody)
    } else {
        ("announceWinnersTemplate", mentions(winners))
    };
    let named = Named {
        winners: &named_winners,
        server,
        ..Named::default()
    };
    let text = filled(look.text(template), draw, &named);
    (!text.trim().is_empty()).then(|| cut_text(&text, LONGEST_MESSAGE).to_string())
}
