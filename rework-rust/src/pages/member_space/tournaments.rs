//! The tournaments of the member, by server, with how they went.
use runique::{http::request::Request as Page, prelude::*};

use super::member::{Member, ZONE, nothing};
use dashboard_frame::visit::member_visit::render_page;
use guild_tournaments::own_record;
use tools::{
    answers::route_answers::read_long_answer,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{text, text_with},
    },
};

const TEMPLATE: &str = "pages/member_space/_tournaments.html";
const NOT_STARTED: &str = "REGISTRATION";

/// `GET /api/user/me/tournaments`
#[derive(Deserialize)]
struct Saved {
    guilds: Vec<OfServer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfServer {
    guild_name: String,
    totals: Totals,
    tournaments: Vec<Played>,
}

#[derive(Deserialize)]
struct Totals {
    played: i64,
    titles: i64,
    podiums: i64,
    wins: i64,
    losses: i64,
}

#[derive(Deserialize)]
struct Played {
    path: String,
    title: String,
    status: String,
    placement: Option<i64>,
    wins: i64,
    losses: i64,
    date: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
struct Server {
    title: String,
    totals: String,
    tournaments: Vec<Tournament>,
}

#[derive(Serialize)]
struct Tournament {
    address: String,
    title: String,
    is_won: bool,
    /// Their place, then what they won and lost.
    result: String,
    date: Option<LocalDate>,
}

/// `GET /me/tournaments`
pub async fn show(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let saved =
        read_long_answer::<Saved>(own_record::read(Extension(engine), member.signed_in())).await;
    let servers: Vec<Server> = match saved {
        Some(saved) if !saved.guilds.is_empty() => saved.guilds.into_iter().map(shown).collect(),
        _ => return nothing(),
    };
    render_page(request, TEMPLATE, None, "servers", &servers)
}

fn shown(of: OfServer) -> Server {
    let Totals {
        played,
        titles,
        podiums,
        wins,
        losses,
    } = of.totals;
    let totals = [
        ("played", played),
        ("titles", titles),
        ("podiums", podiums),
        ("wins", wins),
        ("losses", losses),
    ];
    let totals = totals.map(|(name, count)| (name, count.to_string()));
    let totals = totals
        .each_ref()
        .map(|(name, count)| (*name, count.as_str()));
    Server {
        title: text_with("me_trn_title", &[("server", &of.guild_name)]),
        totals: text_with("me_trn_totals", &totals),
        tournaments: of.tournaments.into_iter().map(Tournament::of).collect(),
    }
}

impl Tournament {
    fn of(played: Played) -> Self {
        let result = if played.status == NOT_STARTED {
            text("me_trn_registered")
        } else {
            let standing = played.placement.map_or_else(
                || text("me_trn_in_play"),
                |place| text_with("me_trn_placement", &[("place", &place.to_string())]),
            );
            let (wins, losses) = (played.wins.to_string(), played.losses.to_string());
            let record = text_with("me_trn_record", &[("wins", &wins), ("losses", &losses)]);
            format!("{standing} · {record}")
        };
        Self {
            address: played.path,
            title: played.title,
            is_won: played.placement == Some(1),
            result,
            date: played
                .date
                .map(|date| LocalDate::of(&date, Written::Day, &ZONE)),
        }
    }
}
