//! What the bot answers about the lotteries.
use runique::prelude::*;

use super::{
    WINNERS_ON_A_CARD,
    page_content::{Place, Shown, Won},
};
use crate::server::{Face, moment};
use page_lotteries::{
    answer::{Item, Offer, Prize},
    labels::Labels,
};
use tools::writing::{
    local_dates::DatedText,
    translated_texts::{number, text, text_with},
};

/// What `guild::lotteries::public_page` answers.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) enabled: bool,
    pub(super) guild_name: Option<String>,
    pub(super) guild_icon: Option<String>,
    pub(super) currency: String,
    pub(super) items: Vec<Item>,
    pub(super) roles: Vec<Role>,
    pub(super) lotteries: Vec<Lottery>,
    pub(super) lottery: Option<Lottery>,
}

#[derive(Deserialize)]
pub(super) struct Role {
    pub(super) id: String,
    pub(super) name: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Status {
    Open,
    Drawn,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Lottery {
    pub(super) id: String,
    pub(super) title: String,
    description: Option<String>,
    pub(super) status: Status,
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

impl Winner {
    pub(super) fn shown(&self) -> Won {
        let left = || text("lot_public_member_left");
        let name = self.display_name.clone().unwrap_or_else(left);
        Won {
            rank: self.rank,
            face: Face::of(&self.user_id, &name, self.avatar_url.as_deref()),
        }
    }
}

impl Lottery {
    pub(super) fn shown(self, list: &str, labels: &Labels) -> Shown {
        let prizes: Vec<_> = self
            .prizes
            .iter()
            .map(|prize| labels.prize(prize))
            .collect();
        let prizes_line = prizes.join(" · ");
        let places = (1..).zip(prizes).map(|(rank, prize)| {
            let winner = self
                .winners
                .iter()
                .find(|winner| winner.rank == rank as i64);
            let given = winner.and_then(|winner| winner.prize.as_ref());
            Place {
                rank,
                winner: winner.map(Winner::shown),
                prize: given.map_or(prize, |given| labels.prize(given)),
            }
        });
        let places = places.collect();
        let (tickets, limits) = (self.tickets(), self.limits(labels));
        let is_open = self.status == Status::Open;
        let participants = number(self.participants);
        let sentence = text("lot_draw_on_countdown");
        let (draw, draw_end) = sentence.split_once("{when}").unwrap_or((&sentence, ""));
        Shown {
            href: format!("{list}/{}", self.id),
            title: self.title,
            description: self.description.filter(|about| !about.is_empty()),
            image: self.image_url.filter(|image| !image.is_empty()),
            message_url: self.message_url,
            is_open,
            status: text(if is_open {
                "lot_status_open"
            } else {
                "lot_status_drawn"
            }),
            prizes_line,
            tickets,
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
            prizes: places,
            offers: self
                .offers
                .iter()
                .map(|offer| labels.offer(offer))
                .collect(),
            limits,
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
