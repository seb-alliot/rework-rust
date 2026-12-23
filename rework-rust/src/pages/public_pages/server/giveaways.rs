//! `/{guild_id}/giveaways[/{giveaway_id}]`: the giveaways of a server, then one
//! of them, as their messages on Discord tell them.
use runique::{axum::extract::Request, prelude::*};

use super::{Face, Notice, Server, moment, opened, rendered, texts_with_frame};
use crate::{
    bot::relay::{Refusal, read_from_bot_or_why},
    pages::{
        dashboard::shared::{
            local_dates::{DatedText, LocalDate},
            refusal_texts,
            translated_texts::{Texts, text, text_with},
        },
        public_pages::is_plain,
    },
};

const TEMPLATE: &str = "pages/public_server/giveaways.html";
/// Only the list has its like on a site.
const OLD_AS: &str = "giveaways";

const TEXTS: &[&str] = &[
    "giveaway_public_back",
    "giveaway_public_channel",
    "giveaway_public_countdown_over",
    "giveaway_public_creator",
    "giveaway_public_creator_unknown",
    "giveaway_public_description_title",
    "giveaway_public_header_subtitle",
    "giveaway_public_join_hint",
    "giveaway_public_no_winners",
    "giveaway_public_rewards_title",
    "giveaway_public_stat_active",
    "giveaway_public_stat_participants",
    "giveaway_public_stat_total",
    "giveaway_public_stat_winners",
    "giveaway_public_status_ended",
    "giveaway_public_time_left",
    "giveaway_public_validation_required",
    "giveaway_public_view_on_discord",
    "giveaway_public_winners_hidden",
    "giveaway_public_winners_pending_note",
    "giveaway_public_winners_title",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    #[serde(default)]
    giveaway_id: Option<String>,
}

/// `/api/public/guilds/{guild_id}/giveaways[/{giveaway_id}]`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    enabled: bool,
    guild_name: Option<String>,
    guild_icon: Option<String>,
    giveaways: Vec<Giveaway>,
    giveaway: Option<Giveaway>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Active,
    PendingValidation,
    Validated,
    #[serde(other)]
    Ended,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Giveaway {
    id: String,
    prize: String,
    description: Option<String>,
    status: Status,
    ended: bool,
    need_validation: bool,
    winner_count: i64,
    participant_count: i64,
    ends_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
    channel_id: Option<String>,
    channel_name: Option<String>,
    message_url: Option<String>,
    creator: Option<Person>,
    #[serde(default)]
    winners: Vec<Person>,
    #[serde(default)]
    winners_pending: bool,
    rewards: Rewards,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    user_id: String,
    display_name: String,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rewards {
    coins: i64,
    xp: i64,
    item_name: Option<String>,
}

/// What `pages/public_server/giveaways.html` shows.
#[derive(Serialize)]
struct GiveawaysPage {
    server: Server,
    title: String,
    description: String,
    list_href: String,
    /// One giveaway, shown or not: a link leads back to the list.
    is_one: bool,
    notice: Option<Notice>,
    figures: Option<Figures>,
    sections: Vec<Section>,
    detail: Option<Shown>,
    clock_texts: Texts,
    text: Texts,
}

#[derive(Serialize)]
struct Figures {
    active: usize,
    all: usize,
    participants: i64,
    winners: usize,
}

#[derive(Serialize)]
struct Section {
    icon: &'static str,
    title: String,
    giveaways: Vec<Shown>,
}

#[derive(Serialize)]
struct Shown {
    href: String,
    prize: String,
    description: Option<String>,
    status: String,
    /// As a `pub-pill`.
    tone: &'static str,
    is_active: bool,
    /// When it ends, for the clock.
    until: String,
    ended: LocalDate,
    participant_count: i64,
    participants: String,
    winner_count: i64,
    winner_slots: String,
    channel: String,
    message_url: Option<String>,
    rewards: Vec<Reward>,
    needs_validation: bool,
    winners: Vec<Face>,
    are_winners_pending: bool,
    creator: Option<Face>,
    created: DatedText,
}

#[derive(Serialize)]
struct Reward {
    icon: &'static str,
    text: String,
}

impl Status {
    fn label(self) -> String {
        text(match self {
            Self::Active => "giveaway_public_status_active",
            Self::PendingValidation => "giveaway_public_status_pending",
            Self::Validated => "giveaway_public_status_validated",
            Self::Ended => "giveaway_public_status_ended",
        })
    }

    /// The colors of the message on Discord.
    fn tone(self) -> &'static str {
        match self {
            Self::Active => "primary",
            Self::PendingValidation => "warning",
            Self::Validated => "success",
            Self::Ended => "danger",
        }
    }
}

impl Person {
    fn face(&self) -> Face {
        Face::of(
            &self.user_id,
            &self.display_name,
            self.avatar_url.as_deref(),
        )
    }
}

impl Rewards {
    fn shown(&self) -> Vec<Reward> {
        let mut shown = Vec::new();
        for (count, icon, name) in [
            (self.coins, "coins", "giveaway_public_reward_coins"),
            (self.xp, "sparkles", "giveaway_public_reward_xp"),
        ] {
            if count > 0 {
                shown.push(Reward {
                    icon,
                    text: text_with(name, &[("count", &count.to_string())]),
                });
            }
        }
        if let Some(item) = self.item_name.as_deref().filter(|name| !name.is_empty()) {
            shown.push(Reward {
                icon: "package",
                text: text_with("giveaway_public_reward_item", &[("name", item)]),
            });
        }
        shown
    }
}

impl Giveaway {
    fn shown(&self, list: &str) -> Shown {
        let counted = |name: &str, count: i64| text_with(name, &[("count", &count.to_string())]);
        let channel = self
            .channel_name
            .as_ref()
            .filter(|name| !name.is_empty())
            .or(self.channel_id.as_ref());
        Shown {
            href: format!("{list}/{}", self.id),
            prize: self.prize.clone(),
            description: self.description.clone().filter(|about| !about.is_empty()),
            status: self.status.label(),
            tone: self.status.tone(),
            is_active: self.status == Status::Active,
            until: self.ends_at.to_rfc3339(),
            ended: moment(&self.ends_at),
            participant_count: self.participant_count,
            participants: counted("giveaway_public_participants", self.participant_count),
            winner_count: self.winner_count,
            winner_slots: counted("giveaway_public_winner_slots", self.winner_count),
            channel: channel.cloned().unwrap_or_default(),
            message_url: self.message_url.clone(),
            rewards: self.rewards.shown(),
            needs_validation: self.need_validation,
            winners: self.winners.iter().map(Person::face).collect(),
            are_winners_pending: self.winners_pending,
            creator: self.creator.as_ref().map(Person::face),
            created: DatedText::of("giveaway_public_created_on", moment(&self.created_at)),
        }
    }
}

pub async fn giveaways(
    Path(InPath {
        guild_id,
        giveaway_id,
    }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    if giveaway_id.as_deref().is_some_and(|id| !is_plain(id)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let old_as = giveaway_id.is_none().then_some(OLD_AS);
    let request = match opened(&engine, &guild_id, old_as, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (parts, body) = request.into_parts();
    let list = format!("/{guild_id}/giveaways");
    let address = match &giveaway_id {
        Some(id) => format!("/api/public/guilds{list}/{id}"),
        None => format!("/api/public/guilds{list}"),
    };
    let answer = read_from_bot_or_why::<Answer>(&parts, &address).await;
    let page = GiveawaysPage::of(guild_id, list, giveaway_id.is_some(), answer);
    rendered(
        Request::from_parts(parts, body),
        TEMPLATE,
        "giveaways",
        &page,
    )
    .await
}

fn lost() -> Notice {
    Notice::new(
        "search",
        text("giveaway_public_not_found_title"),
        text("giveaway_public_not_found_desc"),
    )
}

/// What the page says when it has nothing to show.
fn notice_of(answer: &Answer, is_one: bool) -> Option<Notice> {
    let said = |title: &str, about: &str| Some(Notice::new("gift", text(title), text(about)));
    if !answer.enabled {
        said(
            "giveaway_public_disabled_title",
            "giveaway_public_disabled_desc",
        )
    } else if is_one && answer.giveaway.is_none() {
        Some(lost())
    } else if !is_one && answer.giveaways.is_empty() {
        said("giveaway_public_empty_title", "giveaway_public_empty_desc")
    } else {
        None
    }
}

impl GiveawaysPage {
    fn of(guild_id: String, list: String, is_one: bool, answer: Result<Answer, Refusal>) -> Self {
        let (answer, notice) = match answer {
            Ok(answer) => {
                let notice = notice_of(&answer, is_one);
                (answer, notice)
            }
            Err(refusal) if is_one && refusal.status == StatusCode::NOT_FOUND => {
                (Answer::default(), Some(lost()))
            }
            Err(refusal) => {
                let why = refusal_texts::why(refusal);
                let failed = Notice::failure(text("giveaway_public_error_title"), why);
                (Answer::default(), Some(failed))
            }
        };
        let all = &answer.giveaways;
        let of_state = |is_ended: bool| -> Vec<Shown> {
            all.iter()
                .filter(|giveaway| giveaway.ended == is_ended)
                .map(|giveaway| giveaway.shown(&list))
                .collect()
        };
        let (active, ended) = (of_state(false), of_state(true));
        let figures = (!all.is_empty()).then(|| Figures {
            active: active.len(),
            all: all.len(),
            participants: all.iter().map(|one| one.participant_count).sum(),
            winners: all.iter().map(|one| one.winners.len()).sum(),
        });
        let sections = [
            ("clock", "giveaway_public_section_active", active),
            ("trophy", "giveaway_public_section_ended", ended),
        ]
        .into_iter()
        .filter(|(.., giveaways)| !giveaways.is_empty())
        .map(|(icon, name, giveaways)| Section {
            icon,
            title: text_with(name, &[("count", &giveaways.len().to_string())]),
            giveaways,
        })
        .collect();
        let server = Server::of(guild_id, answer.guild_name, answer.guild_icon);
        let name = server.said();
        Self {
            title: match &answer.giveaway {
                Some(one) => text_with(
                    "giveaway_public_detail_page_title",
                    &[("prize", &one.prize), ("guildName", name)],
                ),
                None => text_with("giveaway_public_page_title", &[("guildName", name)]),
            },
            description: text_with("giveaway_public_meta_desc", &[("guildName", name)]),
            is_one,
            notice,
            figures,
            sections,
            detail: answer.giveaway.map(|one| one.shown(&list)),
            clock_texts: clock_texts(),
            text: texts_with_frame(TEXTS),
            list_href: list,
            server,
        }
    }
}

/// The units of the clocks, under the names `js/shared/server_page.js` reads.
pub(super) fn clock_texts() -> Texts {
    [
        ("days", "giveaway_public_cd_days"),
        ("hours", "giveaway_public_cd_hours"),
        ("minutes", "giveaway_public_cd_minutes"),
        ("seconds", "giveaway_public_cd_seconds"),
    ]
    .into_iter()
    .map(|(unit, name)| (unit, text(name)))
    .collect()
}
