//! Contenu: what the members post. The kinds of message, the emojis (in the
//! messages and as reactions) and their server of origin, the stickers, the
//! GIFs, the sites linked, the formatting and the style of the messages. It
//! follows every filter; one view at a time.
mod bot_answers;
mod emojis;
mod formatting;
mod gifs;
mod kinds;
mod origins;
mod reading;
mod sites;
mod stickers;

use runique::prelude::*;

use bot_answers::{Answer, BanList};
use guild_analytics::conversation::posted_content;
use guild_automod::emoji_bans;
use guild_core::access::Own;
use reading::Reading;
use server_analytics_frame::{
    drawing::{
        chart_card::written_number,
        parts::{Bar, Shares},
    },
    overview::Ask,
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::{Figure, PageTab},
    writing::translated_texts::text_with,
};

/// What the bot puts back in the messages of old, while it does.
const BACKFILLING: [&str; 2] = ["PENDING", "IN_PROGRESS"];

/// What the address says of the view.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `reactions`: the emojis used as reactions.
    emojis: Option<String>,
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

/// `None` when the statistics can't be read.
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
    let (answer, bans) = tokio::join!(
        read_answer::<Answer>(async {
            posted_content::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        bans
    );
    let answer = answer?;
    let messages = answer.totals.get("messages").copied().unwrap_or_default();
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
    let seen = Reading {
        ask,
        answer: &answer,
        bans: bans.as_ref(),
        messages,
    };
    match view {
        "emojis" => emojis::show(&mut shown, &seen, asked),
        "stickers" => stickers::show(&mut shown, &seen),
        "gifs" => gifs::show(&mut shown, &seen),
        "sites" => sites::show(&mut shown, &seen),
        "formatting" => formatting::show(&mut shown, &seen),
        _ => kinds::show(&mut shown, &seen),
    }
    Some(shown)
}
