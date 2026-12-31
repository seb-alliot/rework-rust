//! The message of a menu: what it says, its buttons, and its place on Discord.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::ActiveValue::Unchanged,
    translation::Lang,
};

use super::sent_menu::{ADD_ONLY, EXCLUSIVE, MOST_BUTTONS, button_mode, menu_mode};
use base_discord::{
    DiscordError,
    requests::messages::{
        self, Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::{
        emojis::Emojis,
        server::{self, Server},
    },
};
use base_redis::role_sizes;
use base_web::response::Failure;
use base_writing::sent_values::{Filled, cut_text, length};
use entities_community_life::reaction_role_menu::{ActiveModel, Model};
use guild_core::language;

const USUAL_COLOR: u32 = 0x58_65F2;
const LONGEST_LABEL: usize = 80;
const BUTTONS_BY_ROW: usize = 5;

/// Posts the message of the menu, or writes it again where it is. Gives the menu with
/// the message it has now. A failure is only told in the logs: the menu is saved, and
/// the page offers to publish it again.
pub(super) async fn publish(engine: &AEngine, menu: Model) -> Model {
    match written(engine, &menu).await {
        Ok(Some(message_id)) => Model {
            message_id: Some(message_id),
            ..menu
        },
        Ok(None) => menu,
        Err(failure) => {
            let why = failure.said();
            tracing::error!(menu_id = %menu.id, ?why, "message du menu de rôles non publié");
            menu
        }
    }
}

/// Writes the message of the menu again, posting it where someone removed it.
pub async fn write_menu_again(engine: &AEngine, menu: &Model) -> Result<(), Failure> {
    written(engine, menu).await.map(|_| ())
}

/// The identifier of the message when it is a new one.
async fn written(engine: &AEngine, menu: &Model) -> Result<Option<String>, Failure> {
    let lang = language::spoken_on(&engine.db, &menu.guild_id).await;
    let sizes = if menu.show_counts {
        members_by_role(engine, &menu.guild_id).await
    } else {
        HashMap::new()
    };
    let message = message_of(menu, lang, &Emojis::of_discord().await, &sizes);
    let known = menu.message_id.as_deref();
    let posted = messages::edit_or_post(&menu.channel_id, known, &message).await?;
    if known == Some(posted.as_str()) {
        return Ok(None);
    }
    ActiveModel {
        id: Unchanged(menu.id.clone()),
        message_id: Set(Some(posted.clone())),
        ..<ActiveModel as Default>::default()
    }
    .update(&engine.db)
    .await?;
    Ok(Some(posted))
}

/// How many members have each role of the server. Without an answer, the buttons are
/// published without numbers.
async fn members_by_role(engine: &AEngine, guild_id: &str) -> HashMap<String, i64> {
    let sizes = role_sizes::of_server(engine, guild_id);
    match tokio::try_join!(server::server(guild_id), sizes) {
        Ok((server, sizes)) => with_empty_roles(&server, &sizes),
        Err(error) => {
            tracing::warn!(%error, guild_id, "membres par rôle illisibles");
            HashMap::new()
        }
    }
}

/// How many members have each role of the server right now: what the dashboard keeps may
/// be from before the change.
pub(super) async fn members_by_role_now(
    guild_id: &str,
) -> Result<HashMap<String, i64>, DiscordError> {
    let sizes = server::ask_role_sizes(guild_id);
    let (server, sizes) = tokio::try_join!(server::server(guild_id), sizes)?;
    Ok(with_empty_roles(&server, &sizes))
}

/// Discord may leave out a role nobody has; one that isn't there shows no number.
fn with_empty_roles(server: &Option<Server>, sizes: &HashMap<String, i64>) -> HashMap<String, i64> {
    let roles = server.iter().flat_map(|server| &server.roles);
    roles
        .map(|role| {
            let members = sizes.get(&role.id).copied().unwrap_or(0);
            (role.id.clone(), members)
        })
        .collect()
}

/// The menu inside another message: nothing writes that one again, so it shows no number,
/// and its buttons name their menu for the click to find it.
pub fn copy_of(menu: &Model, lang: Lang, emojis: &Emojis) -> Message {
    let ending = format!(":{}", menu.id);
    built(menu, lang, emojis, &HashMap::new(), &ending)
}

pub(super) fn message_of(
    menu: &Model,
    lang: Lang,
    emojis: &Emojis,
    sizes: &HashMap<String, i64>,
) -> Message {
    built(menu, lang, emojis, sizes, "")
}

/// `ending` closes the name of each button.
fn built(
    menu: &Model,
    lang: Lang,
    emojis: &Emojis,
    sizes: &HashMap<String, i64>,
    ending: &str,
) -> Message {
    let options = menu.options.as_array().map(Vec::as_slice);
    let options = options.unwrap_or_default();
    let mode = menu_mode(Some(&menu.button_mode));
    let own = menu.description.filled();
    let description = match own {
        Some(own) => emojis.draw(own),
        None => lang.get(usual_description(options, mode)).into_owned(),
    };
    let embed = Embed {
        title: emojis.draw(&menu.title),
        description: Some(description),
        color: menu.embed_color.as_deref().map_or(USUAL_COLOR, |color| {
            u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(USUAL_COLOR)
        }),
        ..Default::default()
    };
    let buttons: Vec<Button> = options
        .iter()
        .take(MOST_BUTTONS)
        .enumerate()
        .map(|(at, option)| button(at, option, sizes, ending))
        .collect();
    let rows = buttons
        .chunks(BUTTONS_BY_ROW)
        .map(|row| Component::buttons(row.to_vec()));
    Message::embed(embed).with_components(rows.collect())
}

/// What the buttons really do: promising a way back where there is none would have the
/// members click for nothing.
fn usual_description(options: &[Value], mode: &'static str) -> &'static str {
    if mode == EXCLUSIVE {
        return "bot.panel_reactionroles_description_exclusive";
    }
    let clicks: HashSet<&str> = options
        .iter()
        .map(|option| button_mode(option["mode"].as_str()).unwrap_or(mode))
        .collect();
    if clicks.len() > 1 {
        "bot.panel_reactionroles_description_mixed"
    } else if clicks.contains(ADD_ONLY) {
        "bot.panel_reactionroles_description_add_only"
    } else {
        "bot.panel_reactionroles_description"
    }
}

fn button(at: usize, option: &Value, sizes: &HashMap<String, i64>, ending: &str) -> Button {
    let part = |name: &str| option[name].as_str().unwrap_or_default();
    let (label, role_id) = (part("label"), part("roleId"));
    let label = match sizes.get(role_id) {
        Some(members) => {
            let counted = format!(" · {members}");
            let longest = LONGEST_LABEL.saturating_sub(length(&counted));
            format!("{}{counted}", cut_text(label, longest))
        }
        None => label.to_string(),
    };
    let style = match part("style") {
        "primary" => Style::Primary,
        "success" => Style::Success,
        "danger" => Style::Danger,
        _ => Style::Secondary,
    };
    // Two buttons may give the same role in two ways, and Discord wants each name once.
    let button = Button::new(style, format!("role_toggle:{role_id}:{at}{ending}"), label);
    match part("emoji") {
        "" => button,
        emoji => button.with_emoji(emoji),
    }
}
