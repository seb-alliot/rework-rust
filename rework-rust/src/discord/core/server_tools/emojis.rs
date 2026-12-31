//! `/emojis`: the card of an emoji, and the roles that may use one of the server
//! (`apps/bot/src/commands/moderation/emojis.ts`).
use runique::{prelude::*, regex::Regex};
use twilight_model::guild::Permissions;
use unicode_segmentation::UnicodeSegmentation;

use base_discord::{
    requests::messages::{
        Embed, Message,
        components::Component,
        menus::{Asked, Menu},
    },
    rights::reach::{by_height, top_role},
    server_content::{
        expressions::{Emoji, emojis, keep_emoji_for},
        server::{self, Role, Server},
    },
};
use discord_analytics::owner_of_emoji;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds::asked_by, lists::joined_within, panels::PRIMARY},
    sending::calls::{Call, CommandCall, ComponentCall},
};

use crate::{
    answers::{refuse, show_embed},
    cards,
};

/// The emoji, then `allow` or `except`, follow.
pub const MENU: &str = "emojirole:";
const REFUSED: &str = "fi_error_title";
/// The roles chosen are those that may not use it.
const EXCEPT: &str = "except";
const MOST_ROLES: u8 = 25;
/// The roles named in the answer, which has room for 2000 characters.
const LONGEST_LIST: usize = 1500;

static CUSTOM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^<(a?):([0-9A-Za-z_]{2,32}):([0-9]{15,25})>$").expect("the pattern is valid")
});
static ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{15,25}$").expect("the pattern is valid"));
/// A pictogram, a flag or a key: a digit or a letter alone isn't one.
static PLAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\p{Extended_Pictographic}|[\x{1F1E6}-\x{1F1FF}]|\x{20E3}")
        .expect("the pattern is valid")
});

/// What was typed.
enum Typed {
    OfServer {
        id: String,
        /// Unknown when only the identifier was given.
        name: Option<String>,
        is_animated: bool,
    },
    Plain(String),
}

fn read(text: &str) -> Option<Typed> {
    let text = text.trim();
    if let Some(found) = CUSTOM.captures(text) {
        return Some(Typed::OfServer {
            id: found[3].to_string(),
            name: Some(found[2].to_string()),
            is_animated: &found[1] == "a",
        });
    }
    if ID.is_match(text) {
        return Some(Typed::OfServer {
            id: text.to_string(),
            name: None,
            is_animated: false,
        });
    }
    let is_one = text.graphemes(true).count() == 1 && PLAIN.is_match(text);
    is_one.then(|| Typed::Plain(text.to_string()))
}

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse(call, REFUSED, "fi_guild_only").await;
    };
    let typed = read(call.text("emoji").unwrap_or_default());
    if call.path() == ["roles"] {
        ask_roles(call, guild_id, typed).await
    } else {
        show_card(call, guild_id, typed).await
    }
}

async fn show_card(call: &CommandCall, guild_id: &str, typed: Option<Typed>) -> Result<(), Failed> {
    let Some(typed) = typed else {
        return refuse(call, REFUSED, "fi_emojis_invalid").await;
    };
    call.answer_later_privately().await?;
    let mut embed = Embed {
        color: PRIMARY,
        footer: Some(asked_by(call)),
        ..Embed::default()
    };
    match typed {
        Typed::Plain(emoji) => {
            let codes = emoji.chars().map(|c| format!("U+{:04X}", u32::from(c)));
            let codes = Vec::from_iter(codes).join(" ");
            let details = said_with(call.lang, "fi_emojis_unicode", &[("codes", &codes)]);
            embed.title = emoji;
            embed.description = Some(details);
        }
        Typed::OfServer {
            id,
            name,
            is_animated,
        } => {
            if let Some(card) = cards::of_emoji(call, guild_id, &id).await? {
                return show_embed(call, Message::embed(card)).await;
            }
            let details = match owner_of_emoji(&id) {
                Some(owner) => {
                    let kind = if is_animated { "gif" } else { "png" };
                    let address = format!("https://cdn.discordapp.com/emojis/{id}.{kind}");
                    embed.thumbnail = Some(address);
                    said_with(call.lang, "fi_emojis_foreign", &[("guild", &owner.name)])
                }
                None => {
                    let kind = cards::kind_of_emoji(call.lang, is_animated);
                    let values = [("id", id.as_str()), ("kind", &kind)];
                    said_with(call.lang, "fi_emojis_unknown", &values)
                }
            };
            embed.title = name.map_or(id, |name| format!(":{name}:"));
            embed.description = Some(details);
        }
    }
    show_embed(call, Message::embed(embed)).await
}

fn manages_emojis(call: &Call) -> bool {
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    permissions.is_some_and(|permissions| {
        permissions.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_GUILD_EXPRESSIONS)
    })
}

async fn emoji_of(guild_id: &str, id: &str) -> Result<Option<Emoji>, Failed> {
    let emojis = emojis(guild_id).await?;
    Ok(emojis.into_iter().find(|emoji| emoji.id == id))
}

fn written(emoji: &Emoji) -> String {
    let mark = if emoji.animated { "a" } else { "" };
    format!("<{mark}:{}:{}>", emoji.name, emoji.id)
}

async fn ask_roles(call: &CommandCall, guild_id: &str, typed: Option<Typed>) -> Result<(), Failed> {
    if !manages_emojis(call) {
        return refuse(call, REFUSED, "fi_emojis_need_perm").await;
    }
    let id = match typed {
        None => return refuse(call, REFUSED, "fi_emojis_invalid").await,
        Some(Typed::Plain(_)) => return refuse(call, REFUSED, "fi_emojis_not_in_guild").await,
        Some(Typed::OfServer { id, .. }) => id,
    };
    call.answer_later_privately().await?;
    let Some(emoji) = emoji_of(guild_id, &id).await? else {
        return refuse(call, REFUSED, "fi_emojis_not_in_guild").await;
    };
    let is_except = call.text("mode") == Some(EXCEPT);
    let (mode, prompt) = if is_except {
        (EXCEPT, "fi_emojis_prompt_except")
    } else {
        ("allow", "fi_emojis_prompt_allow")
    };
    let asked = Asked {
        least: 0,
        most: MOST_ROLES,
        ..Asked::one(
            format!("{MENU}{id}:{mode}"),
            said(call.lang, "fi_emojis_placeholder"),
        )
    };
    let chosen = emoji.roles.iter().take(MOST_ROLES.into());
    let chosen = chosen.filter(|_| !is_except).map(String::as_str);
    let prompt = said_with(call.lang, prompt, &[("emoji", &written(&emoji))]);
    let menu = Component::menu(Menu::of_roles(asked, chosen));
    show_embed(call, Message::text(prompt).with_components(vec![menu])).await
}

/// Writes `text` in place of the menu.
async fn close(call: &ComponentCall, text: String) -> Result<(), Failed> {
    call.update(Message::text(text).with_components(Vec::new()))
        .await
}

pub async fn choose_roles(call: &ComponentCall) -> Result<(), Failed> {
    let asked = call.custom_id.strip_prefix(MENU);
    let asked = asked.and_then(|asked| asked.split_once(':'));
    let (Some(guild_id), Some((emoji_id, mode))) = (call.guild_id.as_deref(), asked) else {
        return Ok(());
    };
    call.update_later().await?;
    let say = |text: &str| said(call.lang, &format!("fi_emojis_{text}"));
    if !manages_emojis(call) {
        return close(call, say("need_perm")).await;
    }
    let (found, emoji) = tokio::try_join!(
        async { Ok(server::read_again(guild_id).await?) },
        emoji_of(guild_id, emoji_id)
    )?;
    let (Some(server), Some(emoji)) = ((*found).as_ref(), emoji) else {
        return close(call, say("gone")).await;
    };
    let picked: Vec<&Role> = server
        .roles
        .iter()
        .filter(|role| !server.is_everyone(role) && call.values.contains(&role.id))
        .collect();
    let too_high = above_member(call, server, &picked);
    if !too_high.is_empty() {
        let roles = [("roles", &*mentions(&too_high).join(", "))];
        return close(call, said_with(call.lang, "fi_emojis_hierarchy", &roles)).await;
    }

    // Nobody picked: everybody may use it, whatever the choice was.
    let allowed: Vec<&Role> = if mode == EXCEPT && !picked.is_empty() {
        let others = server.roles.iter();
        others
            .filter(|role| !server.is_everyone(role) && !call.values.contains(&role.id))
            .collect()
    } else {
        picked
    };
    let role_ids: Vec<&str> = allowed.iter().map(|role| role.id.as_str()).collect();
    let reason = format!("/emojis roles par {}", call.user_tag());
    if let Err(refusal) = keep_emoji_for(guild_id, emoji_id, &role_ids, &reason).await {
        let failure = Failed::from(refusal);
        tracing::warn!(%failure, guild_id, emoji_id, "rôles d'un emoji non changés");
        return close(call, failure.told_or(|| say("failed"))).await;
    }
    let emoji = written(&emoji);
    let done = if allowed.is_empty() {
        said_with(call.lang, "fi_emojis_done_all", &[("emoji", &emoji)])
    } else {
        let more = |count: usize| cards::and_more(call.lang, count);
        let roles = joined_within(&mentions(&allowed), ", ", LONGEST_LIST, more);
        let values = [("emoji", emoji.as_str()), ("roles", &roles)];
        said_with(call.lang, "fi_emojis_done", &values)
    };
    close(call, done).await
}

fn mentions(roles: &[&Role]) -> Vec<String> {
    let mentions = roles.iter().map(|role| format!("<@&{}>", role.id));
    mentions.collect()
}

/// Those of `roles` that aren't below the member's own; the owner picks any.
fn above_member<'a>(call: &Call, server: &Server, roles: &[&'a Role]) -> Vec<&'a Role> {
    if server.belongs_to(&call.user_id) {
        return Vec::new();
    }
    let member = call.described_member();
    let top = member.as_ref().and_then(|member| top_role(server, member));
    let roles = roles.iter().copied();
    roles
        .filter(|role| top.is_none_or(|top| !by_height(role, top).is_lt()))
        .collect()
}
