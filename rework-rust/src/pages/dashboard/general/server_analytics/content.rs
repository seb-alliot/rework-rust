//! Contenu: what the members post. The kinds of message, the emojis (in the
//! messages and as reactions) and their server of origin, the stickers, the
//! GIFs, the sites linked, the formatting and the style of the messages. It
//! follows every filter; one view at a time.
use std::collections::HashMap;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    chart_card::{SERIES, SERIES_NEUTRAL, written_number},
    overview::Ask,
    parts::{Ban, Bar, Shares, bars, share_of},
};
use crate::formulaires::automod::Picked;
use crate::guild::access::Own;
use crate::guild::automod::emoji_bans;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    measures::{Change, Figure, PageTab},
    page_links::{channel_sheet, server_sheet},
    translated_texts::{percent, text, text_with},
};

/// The families of sites shown apart; the others are put together.
const FAMILIES_SHOWN: usize = 7;
/// What the bot puts back in the messages of old, while it does.
const BACKFILLING: [&str; 2] = ["PENDING", "IN_PROGRESS"];

/// What the address says of the view.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `reactions`: the emojis used as reactions.
    emojis: Option<String>,
}

/// What the bot answers to `/analytics/content`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    item_basis: String,
    totals: HashMap<String, f64>,
    previous: HashMap<String, f64>,
    emojis: Vec<Emoji>,
    reactions: Vec<Emoji>,
    emoji_servers: Vec<Server>,
    reaction_servers: Vec<Server>,
    stickers: Vec<Sticker>,
    sticker_servers: Vec<Server>,
    domains: Vec<Domain>,
    gif_channels: Vec<GifChannel>,
    backfill: Option<Backfill>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Emoji {
    key: String,
    origin: String,
    count: f64,
    name: Option<String>,
    image_url: Option<String>,
    source_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Sticker {
    key: String,
    origin: String,
    count: f64,
    name: Option<String>,
    image_url: String,
    source_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Server {
    guild_id: Option<String>,
    name: Option<String>,
    count: f64,
    items: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Domain {
    domain: String,
    family: String,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct GifChannel {
    channel_id: String,
    name: Option<String>,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Backfill {
    status: String,
    processed: f64,
    total: f64,
}

/// What `/emoji-bans` answers: the bans in force.
#[derive(Deserialize, Default)]
#[serde(default)]
struct BanList {
    rules: Vec<BanRule>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct BanRule {
    id: String,
    kind: String,
    key: String,
}

/// What `components/analytics/content.html` shows.
#[derive(Serialize)]
pub struct ContentView {
    view: &'static str,
    /// Said while the bot reads the messages of old.
    backfill: Option<String>,
    /// The rankings count by channel: the role and the staff don't apply.
    by_channel: bool,
    is_empty: bool,
    figures: Vec<Figure>,
    /// The kinds of message, or the origins.
    shares: Option<Shares>,
    /// The second split: the length of the messages, the families of sites.
    other_shares: Option<Shares>,
    /// The main list, and the side ones.
    items: Vec<Bar>,
    side: Vec<Bar>,
    more: Vec<Bar>,
    /// Messages or reactions, for the emojis.
    modes: Vec<PageTab>,
    description: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, view: &'static str, asked: &Asked) -> Option<ContentView> {
    let settings = ask.settings;
    let path = format!("/analytics/content?{}", settings.query());
    let shows_bans = matches!(view, "emojis" | "stickers");
    let bans = async {
        if shows_bans {
            read_answer::<BanList>(emoji_bans::read(
                ask.visit.engine(),
                Own(ask.visit.member.clone()),
            ))
            .await
        } else {
            None
        }
    };
    let (answer, bans) = tokio::join!(ask.visit.ask_bot::<Answer>(&path), bans);
    let answer = answer?;
    let read = |key: &str| answer.totals.get(key).copied().unwrap_or_default();
    let messages = read("messages");
    let before = answer.previous.get("messages").copied().unwrap_or_default();
    // How far a share of the messages moved, in points.
    let moved = |key: &str| -> Option<Change> {
        if !settings.compare || before <= 0.0 {
            return None;
        }
        let then = answer.previous.get(key).copied().unwrap_or_default();
        Some(Change::points(
            share_of(read(key), messages) - share_of(then, before),
        ))
    };
    let share_figure = |label: &str, key: &str, digits: usize| {
        Figure::new(label, percent(share_of(read(key), messages), digits)).changed(moved(key))
    };
    let mut shown = ContentView {
        view,
        backfill: answer
            .backfill
            .as_ref()
            .filter(|backfill| BACKFILLING.contains(&backfill.status.as_str()))
            .map(|backfill| {
                text_with(
                    "anx_backfill_desc",
                    &[
                        ("processed", &written_number(backfill.processed)),
                        ("total", &written_number(backfill.total)),
                    ],
                )
            }),
        by_channel: answer.item_basis == "channel"
            && (settings.role.is_some() || settings.exclude_staff),
        is_empty: messages == 0.0,
        figures: Vec::new(),
        shares: None,
        other_shares: None,
        items: Vec::new(),
        side: Vec::new(),
        more: Vec::new(),
        modes: Vec::new(),
        description: String::new(),
    };
    if shown.is_empty {
        return Some(shown);
    }
    let banned = |kind: &str, key: &str| {
        bans.as_ref()?
            .rules
            .iter()
            .find(|rule| rule.kind == kind && rule.key == key)
    };
    let ban_of = |kind: &'static str, key: &str, name: Option<&str>, icon: Option<&str>| {
        bans.as_ref()?;
        Some(match banned(kind, key) {
            Some(rule) => Ban {
                label: text("eb_unban"),
                picked: None,
                removes: Some(format!(
                    "{}/emoji-bans/{}/delete",
                    ask.here,
                    urlencoding::encode(&rule.id)
                )),
            },
            None => Ban {
                label: text("eb_ban"),
                picked: Some(
                    json!(Picked {
                        kind: kind.to_string(),
                        key: key.to_string(),
                        name: name.map(str::to_string),
                        icon_url: icon.map(str::to_string),
                    })
                    .to_string(),
                ),
                removes: None,
            },
        })
    };
    match view {
        "emojis" => {
            let is_reactions = asked.emojis.as_deref() == Some("reactions");
            let prefix = if is_reactions { "react" } else { "emoji" };
            let emoji_uses = read("emojiUnicode") + read("emojiGuild") + read("emojiExternal");
            let reaction_uses = read("reactUnicode") + read("reactGuild") + read("reactExternal");
            let servers = answer
                .emoji_servers
                .iter()
                .filter(|server| server.name.is_some() || server.guild_id.is_some())
                .count();
            shown.figures = vec![
                Figure::new("anx_emojis_kpi_uses", written_number(emoji_uses)),
                share_figure("anx_content_kpi_emoji", "withEmoji", 0),
                Figure::new("anx_emojis_kpi_reactions", written_number(reaction_uses)),
                Figure::new("anx_emojis_kpi_servers", written_number(servers as f64))
                    .hint(text("anx_emojis_kpi_servers_hint")),
            ];
            shown.modes = [
                ("messages", "anx_emojis_mode_messages"),
                ("reactions", "anx_emojis_mode_reactions"),
            ]
            .into_iter()
            .map(|(mode, label)| PageTab {
                label: text(label),
                icon: "",
                href: settings.href(
                    "emojis",
                    &[("emojis", (mode == "reactions").then(|| mode.to_string()))],
                ),
                active: (mode == "reactions") == is_reactions,
            })
            .collect();
            shown.shares = Some(Shares::of(vec![
                (
                    text("anx_origin_unicode"),
                    origin_color("unicode"),
                    read(&format!("{prefix}Unicode")),
                ),
                (
                    text("anx_origin_guild"),
                    origin_color("guild"),
                    read(&format!("{prefix}Guild")),
                ),
                (
                    text("anx_origin_external"),
                    origin_color("external"),
                    read(&format!("{prefix}External")),
                ),
            ]));
            let emojis = if is_reactions {
                &answer.reactions
            } else {
                &answer.emojis
            };
            shown.items = bars(
                emojis
                    .iter()
                    .map(|emoji| {
                        let is_unicode = emoji.origin == "unicode";
                        let kind = if is_unicode { "UNICODE" } else { "EMOJI" };
                        Bar {
                            label: if is_unicode {
                                emoji.key.clone()
                            } else {
                                format!(":{}:", emoji.name.as_deref().unwrap_or("?"))
                            },
                            sub: (emoji.origin == "external").then(|| {
                                emoji
                                    .source_name
                                    .clone()
                                    .unwrap_or_else(|| text("anx_source_unknown"))
                            }),
                            value_label: written_number(emoji.count),
                            color: Some(origin_color(&emoji.origin)),
                            image: emoji.image_url.clone(),
                            // Without an image, a server's emoji has its id as key: it overflowed the rows.
                            glyph: Some(if is_unicode {
                                emoji.key.clone()
                            } else {
                                ":".to_string()
                            }),
                            tag: Some(origin_label(&emoji.origin)),
                            ban: ban_of(
                                kind,
                                &emoji.key,
                                Some(emoji.name.as_deref().unwrap_or(&emoji.key)),
                                emoji.image_url.as_deref(),
                            ),
                            ..Bar::default()
                        }
                    })
                    .collect(),
                &emojis.iter().map(|emoji| emoji.count).collect::<Vec<_>>(),
                None,
            );
            shown.side = server_bars(
                ask.visit.guild_id(),
                if is_reactions {
                    &answer.reaction_servers
                } else {
                    &answer.emoji_servers
                },
            );
            let custom = read("emojiGuild") + read("emojiExternal");
            let animated = share_of(read("emojiAnimated"), custom);
            let only = share_of(read("emojiOnly"), messages);
            shown.more = bars(
                vec![
                    Bar {
                        label: text("anx_emoji_style_animated"),
                        sub: Some(text("anx_emoji_style_animated_sub")),
                        value_label: percent(animated, 1),
                        ..Bar::default()
                    },
                    Bar {
                        label: text("anx_emoji_style_only"),
                        sub: Some(text("anx_emoji_style_only_sub")),
                        value_label: percent(only, 1),
                        ..Bar::default()
                    },
                ],
                &[animated, only],
                Some(100.0),
            );
        }
        "stickers" => {
            let uses = read("stickerGuild") + read("stickerExternal") + read("stickerStandard");
            shown.figures = vec![
                Figure::new("anx_stickers_kpi_uses", written_number(uses)),
                share_figure("anx_stickers_kpi_share", "typeSticker", 1),
                Figure::new(
                    "anx_origin_guild",
                    percent(share_of(read("stickerGuild"), uses), 0),
                ),
                Figure::new(
                    "anx_origin_external",
                    percent(share_of(read("stickerExternal"), uses), 0),
                ),
            ];
            shown.shares = Some(Shares::of(vec![
                (
                    text("anx_origin_standard"),
                    origin_color("standard"),
                    read("stickerStandard"),
                ),
                (
                    text("anx_origin_guild"),
                    origin_color("guild"),
                    read("stickerGuild"),
                ),
                (
                    text("anx_origin_external"),
                    origin_color("external"),
                    read("stickerExternal"),
                ),
            ]));
            shown.items = bars(
                answer
                    .stickers
                    .iter()
                    .map(|sticker| Bar {
                        label: sticker
                            .name
                            .clone()
                            .unwrap_or_else(|| text("anx_sticker_unnamed")),
                        sub: Some(if sticker.origin == "standard" {
                            text("anx_origin_standard")
                        } else {
                            sticker
                                .source_name
                                .clone()
                                .unwrap_or_else(|| text("anx_source_unknown"))
                        }),
                        value_label: written_number(sticker.count),
                        color: Some(origin_color(&sticker.origin)),
                        image: Some(sticker.image_url.clone()),
                        ban: (sticker.origin != "standard")
                            .then(|| {
                                ban_of(
                                    "STICKER",
                                    &sticker.key,
                                    sticker.name.as_deref(),
                                    Some(&sticker.image_url),
                                )
                            })
                            .flatten(),
                        ..Bar::default()
                    })
                    .collect(),
                &answer
                    .stickers
                    .iter()
                    .map(|sticker| sticker.count)
                    .collect::<Vec<_>>(),
                None,
            );
            shown.side = server_bars(ask.visit.guild_id(), &answer.sticker_servers);
        }
        "gifs" => {
            let gifs = [
                ("Tenor".to_string(), SERIES[0], read("gifTenor")),
                ("Giphy".to_string(), SERIES[1], read("gifGiphy")),
                (text("anx_gif_upload"), SERIES[2], read("gifUpload")),
                (text("anx_gif_other"), SERIES_NEUTRAL, read("gifOther")),
            ];
            let total: f64 = gifs.iter().map(|(_, _, value)| value).sum();
            shown.figures = vec![
                Figure::new("anx_gif_kpi_count", written_number(total)),
                share_figure("anx_gif_kpi_share", "typeGif", 1),
                Figure::new(
                    "anx_gif_tenor",
                    percent(share_of(read("gifTenor"), total), 0),
                ),
                Figure::new(
                    "anx_gif_upload",
                    percent(share_of(read("gifUpload"), total), 0),
                ),
            ];
            shown.description = text_with(
                "anx_gif_desc",
                &[("share", &percent(share_of(read("typeGif"), messages), 1))],
            );
            let values: Vec<f64> = gifs.iter().map(|(_, _, value)| *value).collect();
            shown.items = bars(
                gifs.into_iter()
                    .map(|(label, color, value)| Bar {
                        label,
                        sub: Some(written_number(value)),
                        value_label: percent(share_of(value, total), 1),
                        color: Some(color),
                        ..Bar::default()
                    })
                    .collect(),
                &values,
                None,
            );
            shown.side = bars(
                answer
                    .gif_channels
                    .iter()
                    .map(|channel| Bar {
                        label: channel
                            .name
                            .as_ref()
                            .map_or_else(|| text("anx_channel_deleted"), |name| format!("#{name}")),
                        value_label: written_number(channel.count),
                        color: Some(SERIES[1]),
                        href: channel_sheet(ask.visit.guild_id(), &channel.channel_id),
                        ..Bar::default()
                    })
                    .collect(),
                &answer
                    .gif_channels
                    .iter()
                    .map(|channel| channel.count)
                    .collect::<Vec<_>>(),
                None,
            );
        }
        "sites" => {
            let invites = answer
                .domains
                .iter()
                .find(|domain| domain.domain == "discord.gg")
                .map_or(0.0, |domain| domain.count);
            shown.figures = vec![
                share_figure("anx_content_kpi_link", "withLink", 1),
                Figure::new("anx_sites_kpi_messages", written_number(read("withLink"))),
                Figure::new(
                    "anx_type_link",
                    percent(share_of(read("typeLink"), messages), 1),
                )
                .hint(text("anx_sites_kpi_type_hint")),
                Figure::new("anx_sites_kpi_invites", written_number(invites)),
            ];
            let mut families: Vec<(String, f64)> = Vec::new();
            for domain in &answer.domains {
                match families
                    .iter_mut()
                    .find(|(family, _)| *family == domain.family)
                {
                    Some((_, count)) => *count += domain.count,
                    None => families.push((domain.family.clone(), domain.count)),
                }
            }
            families.sort_by(|a, b| b.1.total_cmp(&a.1));
            let rest: f64 = families
                .iter()
                .skip(FAMILIES_SHOWN)
                .map(|(_, count)| count)
                .sum();
            let mut parts: Vec<(String, &'static str, f64)> = families
                .iter()
                .take(FAMILIES_SHOWN)
                .enumerate()
                .map(|(at, (family, count))| (family_label(family), SERIES[at], *count))
                .collect();
            if rest > 0.0 {
                parts.push((text("anx_family_other"), SERIES_NEUTRAL, rest));
            }
            shown.other_shares = Some(Shares::of(parts));
            shown.items = bars(
                answer
                    .domains
                    .iter()
                    .map(|domain| Bar {
                        label: domain.domain.clone(),
                        sub: Some(family_label(&domain.family)),
                        value_label: written_number(domain.count),
                        ..Bar::default()
                    })
                    .collect(),
                &answer
                    .domains
                    .iter()
                    .map(|domain| domain.count)
                    .collect::<Vec<_>>(),
                None,
            );
        }
        "formatting" => {
            shown.figures = vec![
                share_figure("anx_content_kpi_markdown", "withMarkdown", 1),
                Figure::new("anx_md_code_block", written_number(read("mdCodeBlock"))),
                Figure::new("anx_md_spoiler", written_number(read("mdSpoiler"))),
                Figure::new("anx_md_masked_link", written_number(read("mdMaskedLink"))),
            ];
            shown.description = text_with(
                "anx_markdown_desc",
                &[(
                    "share",
                    &percent(share_of(read("withMarkdown"), messages), 1),
                )],
            );
            let with_markdown = read("withMarkdown");
            let mut marks: Vec<(&str, f64)> = [
                ("mdBold", "anx_md_bold"),
                ("mdItalic", "anx_md_italic"),
                ("mdUnderline", "anx_md_underline"),
                ("mdStrike", "anx_md_strike"),
                ("mdSpoiler", "anx_md_spoiler"),
                ("mdInlineCode", "anx_md_inline_code"),
                ("mdCodeBlock", "anx_md_code_block"),
                ("mdQuote", "anx_md_quote"),
                ("mdHeading", "anx_md_heading"),
                ("mdList", "anx_md_list"),
                ("mdMaskedLink", "anx_md_masked_link"),
                ("mdSubtext", "anx_md_subtext"),
            ]
            .into_iter()
            .map(|(key, label)| (label, read(key)))
            .collect();
            marks.sort_by(|a, b| b.1.total_cmp(&a.1));
            shown.items = bars(
                marks
                    .iter()
                    .map(|(label, value)| Bar {
                        label: text(label),
                        value_label: percent(share_of(*value, with_markdown), 1),
                        ..Bar::default()
                    })
                    .collect(),
                &marks.iter().map(|(_, value)| *value).collect::<Vec<_>>(),
                None,
            );
        }
        _ => {
            shown.figures = vec![
                share_figure("anx_content_kpi_emoji", "withEmoji", 0),
                share_figure("anx_content_kpi_markdown", "withMarkdown", 0),
                share_figure("anx_content_kpi_reaction", "reactedMessages", 0)
                    .hint(text("anx_content_kpi_reaction_hint")),
                share_figure("anx_content_kpi_link", "withLink", 0),
                share_figure("anx_content_kpi_media", "withMedia", 0),
            ];
            shown.description =
                text_with("anx_types_desc", &[("count", &written_number(messages))]);
            // The colours of the palette in their order; past eight, the rare
            // kinds are put together.
            shown.shares = Some(Shares::of(vec![
                (text("anx_type_text"), SERIES_NEUTRAL, read("typeText")),
                (text("anx_type_image"), SERIES[0], read("typeImage")),
                (text("anx_type_gif"), SERIES[1], read("typeGif")),
                (text("anx_type_link"), SERIES[2], read("typeLink")),
                (text("anx_type_video"), SERIES[3], read("typeVideo")),
                (text("anx_type_sticker"), SERIES[4], read("typeSticker")),
                (text("anx_type_forward"), SERIES[5], read("typeForward")),
                (
                    text("anx_type_voice"),
                    SERIES[6],
                    read("typeVoice") + read("typeAudio"),
                ),
                (
                    text("anx_type_other"),
                    SERIES[7],
                    read("typeFile") + read("typePoll"),
                ),
            ]));
            let styles: Vec<(&str, f64)> = [
                ("styleReply", "anx_style_reply"),
                ("styleMention", "anx_style_mention"),
                ("styleThread", "anx_style_thread"),
                ("styleEdited", "anx_style_edited"),
                ("typeForward", "anx_style_forward"),
            ]
            .into_iter()
            .map(|(key, label)| (label, read(key)))
            .collect();
            shown.items = bars(
                styles
                    .iter()
                    .map(|(label, value)| Bar {
                        label: text(label),
                        value_label: percent(share_of(*value, messages), 1),
                        color: Some(SERIES[2]),
                        ..Bar::default()
                    })
                    .collect(),
                &styles.iter().map(|(_, value)| *value).collect::<Vec<_>>(),
                None,
            );
            shown.other_shares = Some(Shares::of(vec![
                (text("anx_length_short"), SERIES[0], read("lenShort")),
                (text("anx_length_medium"), SERIES[1], read("lenMedium")),
                (text("anx_length_long"), SERIES[2], read("lenLong")),
            ]));
        }
    }
    Some(shown)
}

/// The same colours for the emojis and the stickers: an origin is known
/// everywhere.
fn origin_color(origin: &str) -> &'static str {
    match origin {
        "guild" => SERIES[1],
        "external" => SERIES[2],
        _ => SERIES[0],
    }
}

fn origin_label(origin: &str) -> String {
    match origin {
        "unicode" => text("anx_origin_unicode"),
        "standard" => text("anx_origin_standard"),
        "guild" => text("anx_origin_guild"),
        "external" => text("anx_origin_external"),
        other => other.to_string(),
    }
}

fn family_label(family: &str) -> String {
    text(match family {
        "video" => "anx_family_video",
        "stream" => "anx_family_stream",
        "social" => "anx_family_social",
        "discord_invite" => "anx_family_discord_invite",
        "discord" => "anx_family_discord",
        "code" => "anx_family_code",
        "game" => "anx_family_game",
        "music" => "anx_family_music",
        "tech" => "anx_family_tech",
        "tool" => "anx_family_tool",
        "reference" => "anx_family_reference",
        "image" => "anx_family_image",
        "shop" => "anx_family_shop",
        _ => "anx_family_other",
    })
}

/// The servers the emojis or the stickers come from.
fn server_bars(guild_id: &str, servers: &[Server]) -> Vec<Bar> {
    bars(
        servers
            .iter()
            .map(|server| {
                let known = server.name.is_some() || server.guild_id.is_some();
                Bar {
                    label: server.name.clone().unwrap_or_else(|| {
                        text(if server.guild_id.is_some() {
                            "anx_source_private"
                        } else {
                            "anx_source_unknown"
                        })
                    }),
                    sub: Some(text_with(
                        "anx_source_items",
                        &[("count", &written_number(server.items))],
                    )),
                    value_label: written_number(server.count),
                    color: Some(if known { SERIES[2] } else { SERIES_NEUTRAL }),
                    href: server
                        .guild_id
                        .as_deref()
                        .and_then(|id| server_sheet(guild_id, id)),
                    ..Bar::default()
                }
            })
            .collect(),
        &servers
            .iter()
            .map(|server| server.count)
            .collect::<Vec<_>>(),
        None,
    )
}
