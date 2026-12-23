//! `/{guild_id}/lotteries[/{lottery_id}]`: the open lotteries of a server and
//! the latest drawn, then one of them: its prizes, its offers and its winners,
//! never who took part nor what they bought.
use runique::{axum::extract::Request, prelude::serde_json::json, prelude::*};

use super::{Face, Notice, Server, moment, opened, rendered, texts_with_frame};
use crate::{
    bot::relay::Refusal,
    common::request::VisitorIp,
    guild::lotteries::public_page,
    pages::{
        dashboard::{
            economy::lotteries::{
                answer::{Item, Offer, Prize},
                labels::Labels,
            },
            shared::{
                assignable_roles::AssignableRoles,
                local_dates::{DatedText, LocalDate},
                refusal_texts,
                route_answers::{path_of, read_answer_or_why},
                translated_texts::{Texts, number, text, text_with},
            },
        },
        public_pages::is_plain,
    },
};

const TEMPLATE: &str = "pages/public_server/lotteries.html";
const WINNERS_ON_A_CARD: usize = 3;

const TEXTS: &[&str] = &[
    "lot_btn_view_discord",
    "lot_draw_due",
    "lot_offers_heading",
    "lot_prizes_heading",
    "lot_public_back",
    "lot_public_draw",
    "lot_public_join_hint",
    "lot_public_no_winner",
    "lot_public_subtitle",
    "lot_stat_participants",
    "lot_stat_tickets",
    "lot_status_drawn",
    "lot_winners_heading",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    #[serde(default)]
    lottery_id: Option<String>,
}

/// What `guild::lotteries::public_page` answers.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    enabled: bool,
    guild_name: Option<String>,
    guild_icon: Option<String>,
    currency: String,
    items: Vec<Item>,
    roles: Vec<Role>,
    lotteries: Vec<Lottery>,
    lottery: Option<Lottery>,
}

#[derive(Deserialize)]
struct Role {
    id: String,
    name: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Open,
    Drawn,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lottery {
    id: String,
    title: String,
    description: Option<String>,
    status: Status,
    ends_at: DateTime<Utc>,
    drawn_at: Option<DateTime<Utc>>,
    ticket_count: i64,
    max_tickets: Option<i64>,
    max_tickets_per_member: i64,
    participants: i64,
    required_role_ids: Vec<String>,
    offers: Vec<Offer>,
    prizes: Vec<Prize>,
    image_url: Option<String>,
    message_url: Option<String>,
    winners: Vec<Winner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Winner {
    rank: i64,
    user_id: String,
    prize: Option<Prize>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// What `pages/public_server/lotteries.html` shows.
#[derive(Serialize)]
struct LotteriesPage {
    server: Server,
    title: String,
    description: String,
    list_href: String,
    /// One lottery, shown or not: a link leads back to the list.
    is_one: bool,
    notice: Option<Notice>,
    sections: Vec<Section>,
    detail: Option<Shown>,
    text: Texts,
}

#[derive(Serialize)]
struct Section {
    icon: &'static str,
    title: String,
    lotteries: Vec<Shown>,
}

#[derive(Serialize)]
struct Shown {
    href: String,
    title: String,
    description: Option<String>,
    image: Option<String>,
    message_url: Option<String>,
    is_open: bool,
    status: String,
    /// On its card, in one line.
    prizes_line: String,
    tickets: String,
    participants: String,
    participant_count: String,
    /// When it is drawn, for the clock, and the sentence around that clock.
    until: String,
    draw: DatedText,
    draw_end: String,
    drawn: LocalDate,
    /// The first ones, on its card.
    winners: Vec<Won>,
    prizes: Vec<Place>,
    offers: Vec<String>,
    limits: String,
}

#[derive(Clone, Serialize)]
struct Won {
    rank: i64,
    face: Face,
}

/// A prize, with who won it once drawn.
#[derive(Serialize)]
struct Place {
    rank: usize,
    winner: Option<Won>,
    prize: String,
}

impl Winner {
    fn shown(&self) -> Won {
        let left = || text("lot_public_member_left");
        let name = self.display_name.clone().unwrap_or_else(left);
        Won {
            rank: self.rank,
            face: Face::of(&self.user_id, &name, self.avatar_url.as_deref()),
        }
    }
}

impl Lottery {
    fn shown(&self, list: &str, labels: &Labels) -> Shown {
        let prizes: Vec<_> = self
            .prizes
            .iter()
            .map(|prize| labels.prize(prize))
            .collect();
        let places = (1..).zip(&prizes).map(|(rank, prize)| {
            let winner = self
                .winners
                .iter()
                .find(|winner| winner.rank == rank as i64);
            let given = winner.and_then(|winner| winner.prize.as_ref());
            Place {
                rank,
                winner: winner.map(Winner::shown),
                prize: given.map_or_else(|| prize.clone(), |given| labels.prize(given)),
            }
        });
        let is_open = self.status == Status::Open;
        let participants = number(self.participants);
        let sentence = text("lot_draw_on_countdown");
        let (draw, draw_end) = sentence.split_once("{when}").unwrap_or((&sentence, ""));
        Shown {
            href: format!("{list}/{}", self.id),
            title: self.title.clone(),
            description: self.description.clone().filter(|about| !about.is_empty()),
            image: self.image_url.clone().filter(|image| !image.is_empty()),
            message_url: self.message_url.clone(),
            is_open,
            status: text(if is_open {
                "lot_status_open"
            } else {
                "lot_status_drawn"
            }),
            prizes_line: prizes.join(" · "),
            tickets: self.tickets(),
            participants: text_with("lot_public_participants", &[("count", &participants)]),
            participant_count: participants,
            until: self.ends_at.to_rfc3339(),
            draw: DatedText::said(draw, moment(&self.ends_at)),
            draw_end: draw_end.to_string(),
            drawn: moment(self.drawn_at.as_ref().unwrap_or(&self.ends_at)),
            winners: self
                .winners
                .iter()
                .take(WINNERS_ON_A_CARD)
                .map(Winner::shown)
                .collect(),
            prizes: places.collect(),
            offers: self
                .offers
                .iter()
                .map(|offer| labels.offer(offer))
                .collect(),
            limits: self.limits(labels),
        }
    }

    fn tickets(&self) -> String {
        let count = number(self.ticket_count);
        match self.max_tickets.filter(|most| *most > 0) {
            Some(most) => text_with(
                "lot_public_tickets_max",
                &[("count", &count), ("max", &number(most))],
            ),
            None => text_with("lot_public_tickets", &[("count", &count)]),
        }
    }

    /// How many tickets a member may hold, and the roles they need.
    fn limits(&self, labels: &Labels) -> String {
        let limit = match self.max_tickets_per_member {
            1.. => text_with(
                "lot_limit_value",
                &[("count", &number(self.max_tickets_per_member))],
            ),
            _ => text("lot_limit_unlimited"),
        };
        if self.required_role_ids.is_empty() {
            return limit;
        }
        let roles: Vec<_> = self
            .required_role_ids
            .iter()
            .map(|id| format!("@{}", labels.roles.name(id)))
            .collect();
        let roles = text_with("lot_public_roles", &[("roles", &roles.join(", "))]);
        format!("{limit} · {roles}")
    }
}

pub async fn lotteries(
    Path(InPath {
        guild_id,
        lottery_id,
    }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    request: Request,
) -> Response {
    if lottery_id.as_deref().is_some_and(|id| !is_plain(id)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match opened(&engine, &guild_id, None, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (server, asked) = (guild_id.clone(), lottery_id.clone());
    let answer = read_answer_or_why::<Answer>(async move {
        let engine = Extension(engine);
        match asked {
            Some(lottery_id) => {
                let path = path_of(json!({ "guild_id": server, "lottery_id": lottery_id }))?;
                public_page::read_one(engine, visitor, path).await
            }
            None => public_page::read(engine, visitor, Path(server)).await,
        }
    })
    .await;
    let page = LotteriesPage::of(guild_id, lottery_id.is_some(), answer);
    rendered(request, TEMPLATE, "lotteries", &page).await
}

fn lost() -> Notice {
    Notice::new(
        "search",
        text("lot_public_not_found_title"),
        text("lot_public_not_found_desc"),
    )
}

/// What the page says when it has nothing to show.
fn notice_of(answer: &Answer, is_one: bool) -> Option<Notice> {
    let said = |title: &str, about: &str| Some(Notice::new("ticket", text(title), text(about)));
    if !answer.enabled {
        said("lot_public_disabled_title", "lot_public_disabled_desc")
    } else if is_one && answer.lottery.is_none() {
        Some(lost())
    } else if !is_one && answer.lotteries.is_empty() {
        said("lot_public_empty_title", "lot_public_empty_desc")
    } else {
        None
    }
}

impl LotteriesPage {
    fn of(guild_id: String, is_one: bool, answer: Result<Answer, Refusal>) -> Self {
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
                let failed = Notice::failure(text("lot_public_error_title"), why);
                (Answer::default(), Some(failed))
            }
        };
        let list_href = format!("/{guild_id}/lotteries");
        let roles =
            AssignableRoles::named(answer.roles.into_iter().map(|role| (role.id, role.name)));
        let labels = Labels {
            items: &answer.items,
            currency: answer.currency,
            roles: &roles,
        };
        let sections = [
            (Status::Open, "clock", "lot_public_section_open"),
            (Status::Drawn, "trophy", "lot_public_section_drawn"),
        ]
        .into_iter()
        .filter_map(|(status, icon, name)| {
            let lotteries: Vec<_> = answer
                .lotteries
                .iter()
                .filter(|lottery| lottery.status == status)
                .map(|lottery| lottery.shown(&list_href, &labels))
                .collect();
            let count = lotteries.len().to_string();
            (!lotteries.is_empty()).then(|| Section {
                icon,
                title: text_with(name, &[("count", &count)]),
                lotteries,
            })
        })
        .collect();
        let server = Server::of(guild_id, answer.guild_name, answer.guild_icon);
        let name = server.said();
        Self {
            title: match &answer.lottery {
                Some(one) => text_with(
                    "lot_public_detail_title",
                    &[("title", &one.title), ("guildName", name)],
                ),
                None => text_with("lot_public_title", &[("guildName", name)]),
            },
            description: text_with("lot_public_meta_desc", &[("guildName", name)]),
            is_one,
            notice,
            sections,
            detail: answer
                .lottery
                .as_ref()
                .map(|one| one.shown(&list_href, &labels)),
            text: texts_with_frame(TEXTS),
            server,
            list_href,
        }
    }
}
