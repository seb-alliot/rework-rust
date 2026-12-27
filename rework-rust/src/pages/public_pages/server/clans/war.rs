//! `/{guild_id}/clan` and `/{guild_id}/leveling/clan`: the war of the clans, with
//! what their members bet and owe.
use runique::{axum::extract::Request, prelude::*};

use super::{
    Asked, LIST_TEXTS,
    answer::{Clans, Found, clans, find_clan_or_member},
    bets::Bets,
    debts::DebtsTab,
    scores::{ClanCard, ScoreRow, cards, rows},
    season::Season,
    tabs,
};
use crate::server::{FRAME_TEXTS, GuildInPath, Notice, Server, open_public_page, rendered};
use tools::{
    figures::measures::PageTab,
    writing::{
        kept_texts::kept_lists,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/public_server/clans.html";
const OLD_AS: &str = "clans";

const RANKING: &str = "ranking";
const BETS: &str = "bets";
const DEBTS: &str = "debts";

/// What `pages/public_server/clans.html` shows.
#[derive(Serialize)]
struct ClansPage {
    server: Server,
    title: String,
    description: String,
    subtitle: String,
    season: Option<Season>,
    notice: Option<Notice>,
    /// What is looked for, as typed.
    search: String,
    active: &'static str,
    tabs: Vec<PageTab>,
    clans: Vec<ClanCard>,
    scores: Vec<ScoreRow>,
    bets: Option<Bets>,
    debts: Option<DebtsTab>,
    text: &'static Texts,
}

pub async fn clan(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<Asked>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match open_public_page(&engine, &guild_id, Some(OLD_AS), request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (parts, body) = request.into_parts();
    let (answer, found) = tokio::join!(
        clans(&parts, &guild_id),
        find_clan_or_member(&parts, &guild_id, &asked)
    );
    let page = ClansPage::of(guild_id, answer, found.as_ref(), &asked);
    let request = Request::from_parts(parts, body);
    rendered(request, TEMPLATE, "clans", &page).await
}

impl ClansPage {
    fn of(
        guild_id: String,
        answer: Result<Clans, StatusCode>,
        found: Option<&Found>,
        asked: &Asked,
    ) -> Self {
        let (mut answer, notice) = match answer {
            Ok(answer) if answer.enabled && !answer.clans.is_empty() => (answer, None),
            Ok(answer) => {
                let closed = Notice::new(
                    "lock",
                    text("clan_public_disabled_title"),
                    text("clan_public_disabled_desc"),
                );
                (answer, Some(closed))
            }
            Err(_) => {
                let failed = Notice::failure(
                    text("clan_public_error_title"),
                    text("clan_public_error_loading"),
                );
                (Clans::default(), Some(failed))
            }
        };
        let server = Server::of(guild_id, answer.guild_name.take(), answer.guild_icon.take());
        let open = open_tabs(&answer);
        let active = open
            .iter()
            .map(|(tab, _)| *tab)
            .find(|tab| *tab == asked.tab)
            .unwrap_or(RANKING);
        let named = [("guildName", server.said())];
        let debts = answer.open_debts().filter(|_| active == DEBTS);
        Self {
            title: text_with("clan_public_page_title", &named),
            description: text_with("clan_public_meta_desc", &named),
            subtitle: answer.season_name(),
            season: Season::of(&answer),
            notice,
            search: asked.q.trim().to_string(),
            active,
            tabs: if open.len() > 1 {
                tabs(&open, active, asked)
            } else {
                Vec::new()
            },
            clans: if active == RANKING {
                cards(&answer, found)
            } else {
                Vec::new()
            },
            scores: rows(&answer, found, asked),
            bets: (active == BETS).then(|| Bets::of(&answer, found)),
            debts: debts.map(|debts| DebtsTab::of(debts, found)),
            text: kept_lists(&[LIST_TEXTS, FRAME_TEXTS]),
            server,
        }
    }
}

fn open_tabs(answer: &Clans) -> Vec<(&'static str, &'static str)> {
    let mut open = vec![(RANKING, "clan_public_tab_ranking")];
    if answer.bets_enabled {
        open.push((BETS, "clan_public_tab_bets"));
    }
    if answer.open_debts().is_some() {
        open.push((DEBTS, "clan_public_tab_debts"));
    }
    open
}
