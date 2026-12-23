//! `/{guild_id}/clan-rpg`: the clans, their raid and their quests on one page,
//! with whatever of the two the server has on.
use runique::{axum::extract::Request, prelude::*};

use super::{
    Asked, LIST_TEXTS,
    adventures::{
        self, QuestBar, QuestShown, RaidBar, RaidShown, RecapShown, SoloShown, Summary, quest_bars,
    },
    amount,
    answer::{Clans, Debts, Found, RaidStatus, Rpg, clans, found, rpg},
    bets::Bets,
    clock_texts,
    debts::{DebtorRow, DebtsTab},
    percent,
    scores::{ClanCard, ScoreRow, cards, rows},
    season::Season,
    tabs,
};
use crate::pages::{
    dashboard::shared::{
        local_dates::LocalDate,
        measures::PageTab,
        translated_texts::{Texts, text, text_with, texts},
    },
    public_pages::server::{
        GuildInPath, Notice, Server, moment, opened, rendered, texts_with_frame,
    },
};

const TEMPLATE: &str = "pages/public_server/clan_board.html";
const OLD_AS: &str = "clans-rpg";

const RAID: &str = "raid";
const RANKING: &str = "ranking";
const BETS: &str = "bets";
const DEBTS: &str = "debts";
const SOLO: &str = "solo";

const OWN_TEXTS: &[&str] = &[
    "clan_board_fold_members",
    "clan_board_fold_no_debt",
    "clan_board_quest_detail",
    "clan_board_raid_no_team",
    "clan_board_raid_strikers",
    "clan_public_tab_debts",
    "rpg_public_clans_title",
    "rpg_public_raid_bar",
];

/// What `pages/public_server/clan_board.html` shows.
#[derive(Serialize)]
struct BoardPage {
    server: Server,
    title: String,
    description: String,
    subtitle: String,
    icon: &'static str,
    season: Option<Season>,
    notice: Option<Notice>,
    ribbon: Option<Ribbon>,
    /// What is looked for, as typed.
    search: String,
    active: &'static str,
    tabs: Vec<PageTab>,
    recap: Option<RecapShown>,
    clans: Vec<BoardClan>,
    scores: Vec<ScoreRow>,
    bets: Option<Bets>,
    debts: Option<DebtsTab>,
    /// The cards of the clans tell theirs.
    has_debts: bool,
    solo: Option<SoloShown>,
    clock_texts: Texts,
    text: Texts,
}

/// The raid, above everything: the only thing here with a deadline.
#[derive(Serialize)]
struct Ribbon {
    raid: RaidShown,
    /// What the clans do, while each has a boss of its own.
    summary: Option<Summary>,
    health: Option<Health>,
    opened: Option<LocalDate>,
}

/// The health left to the bosses of all the clans.
#[derive(Serialize)]
struct Health {
    percent: f64,
    said: String,
}

#[derive(Serialize)]
struct BoardClan {
    card: ClanCard,
    /// Its boss, by name.
    boss: Option<String>,
    raid: Option<RaidBar>,
    quests: Vec<QuestBar>,
    debtors: Vec<DebtorRow>,
}

/// What both answers tell, whichever came.
struct Board {
    clans: Clans,
    rpg: Rpg,
}

pub async fn board(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<Asked>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match opened(&engine, &guild_id, Some(OLD_AS), request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (parts, body) = request.into_parts();
    let (war, adventures, found) = tokio::join!(
        clans(&parts, &guild_id),
        rpg(&parts, &guild_id),
        found(&parts, &guild_id, &asked)
    );
    let page = BoardPage::of(guild_id, war, adventures, found.as_ref(), &asked);
    let request = Request::from_parts(parts, body);
    rendered(request, TEMPLATE, "board", &page).await
}

impl Ribbon {
    fn of(rpg: &Rpg) -> Option<Self> {
        let raid = rpg.raid.as_ref().filter(|_| rpg.enabled)?;
        let is_open = raid.status == RaidStatus::Open;
        Some(Self {
            raid: RaidShown::of(Some(raid)),
            summary: rpg.raid_of_clans().map(|_| rpg.summary()),
            health: rpg.raid_of_clans().and_then(|_| Health::of(rpg)),
            opened: is_open.then(|| moment(&raid.opens_at)),
        })
    }
}

impl Health {
    /// Those who haven't started yet have a whole boss in front of them.
    fn of(rpg: &Rpg) -> Option<Self> {
        let raids: Vec<_> = rpg
            .clans
            .iter()
            .filter_map(|clan| clan.raid.as_ref())
            .collect();
        let whole = raids.iter().map(|raid| raid.total).fold(0.0, f64::max);
        if whole <= 0.0 {
            return None;
        }
        let fought: f64 = raids
            .iter()
            .filter(|raid| !raid.defeated)
            .map(|raid| raid.remaining)
            .sum();
        let remaining = fought + whole * (rpg.clans.len() - raids.len()) as f64;
        let total = whole * rpg.clans.len() as f64;
        let engaged = text_with(
            "rpg_public_summary",
            &[
                ("engaged", &raids.len().to_string()),
                ("total", &rpg.clans.len().to_string()),
            ],
        );
        Some(Self {
            percent: percent(remaining, total),
            said: format!("{} / {} - {engaged}", amount(remaining), amount(total)),
        })
    }
}

impl Board {
    fn debts(&self) -> Option<&Debts> {
        self.clans.open_debts().filter(|_| self.clans.enabled)
    }

    /// In their order; each one is there only for what is on.
    fn open_tabs(&self) -> Vec<(&'static str, &'static str)> {
        let Self { clans, rpg } = self;
        let has_clans = clans.enabled && !clans.clans.is_empty();
        [
            (rpg.raid_recap.is_some(), RAID, "clan_board_tab_raid"),
            (has_clans, RANKING, "clan_public_tab_ranking"),
            (
                clans.enabled && clans.bets_enabled,
                BETS,
                "clan_public_tab_bets",
            ),
            (self.debts().is_some(), DEBTS, "clan_public_tab_debts"),
            (rpg.enabled, SOLO, "clan_board_tab_solo"),
        ]
        .into_iter()
        .filter(|(is_open, ..)| *is_open)
        .map(|(_, tab, name)| (tab, name))
        .collect()
    }

    /// The first at the top.
    fn ranking(&self, found: Option<&Found>) -> Vec<BoardClan> {
        let quests: Vec<_> = self.rpg.quests.iter().map(QuestShown::of).collect();
        let raid = self.rpg.raid_of_clans();
        let mut ranked: Vec<_> = self
            .clans
            .clans
            .iter()
            .zip(cards(&self.clans, found))
            .collect();
        ranked.sort_by(|(a, _), (b, _)| b.total_xp.total_cmp(&a.total_xp));
        ranked
            .into_iter()
            .map(|(clan, card)| {
                let on_rpg = self.rpg.clans.iter().find(|other| other.id == clan.id);
                let raid = raid.zip(on_rpg);
                let debts = self
                    .debts()
                    .and_then(|debts| debts.clans.iter().find(|debts| debts.id == clan.id));
                BoardClan {
                    card,
                    boss: raid.map(|(raid, _)| raid.boss_name.clone()),
                    raid: raid.map(|(_, clan)| RaidBar::of(clan.raid.as_ref())),
                    quests: on_rpg.map_or_else(Vec::new, |clan| quest_bars(&clan.quests, &quests)),
                    debtors: debts.map_or_else(Vec::new, |debts| {
                        debts.debtors.iter().map(DebtorRow::of).collect()
                    }),
                }
            })
            .collect()
    }
}

impl BoardPage {
    fn of(
        guild_id: String,
        war: Result<Clans, StatusCode>,
        adventures: Result<Rpg, StatusCode>,
        found: Option<&Found>,
        asked: &Asked,
    ) -> Self {
        let is_out_of_reach = war.is_err() && adventures.is_err();
        let mut board = Board {
            clans: war.unwrap_or_default(),
            rpg: adventures.unwrap_or_default(),
        };
        let name = board.clans.guild_name.take();
        let icon = board.clans.guild_icon.take();
        let server = Server::of(
            guild_id,
            name.or_else(|| board.rpg.guild_name.take()),
            icon.or_else(|| board.rpg.guild_icon.take()),
        );
        let open = board.open_tabs();
        let is_open = |tab: &str| open.iter().any(|(other, _)| *other == tab);
        let asked_for = open.iter().find(|(tab, _)| *tab == asked.tab);
        let active = match asked_for {
            Some((tab, _)) => *tab,
            None if is_open(RANKING) => RANKING,
            None => open.first().map_or(RANKING, |(tab, _)| *tab),
        };
        let notice = if is_out_of_reach {
            let title = text("clan_public_error_title");
            Some(Notice::failure(title, text("rpg_public_unavailable")))
        } else if open.is_empty() {
            Some(Notice::new(
                "lock",
                text("clan_board_empty_title"),
                text("clan_board_empty_desc"),
            ))
        } else {
            None
        };
        let has_clans = board.clans.enabled;
        let named = [("guildName", server.said())];
        let is_ranking = active == RANKING && is_open(RANKING);
        let mut said = texts_with_frame(LIST_TEXTS);
        said.extend(texts(adventures::TEXTS));
        said.extend(texts(OWN_TEXTS));
        Self {
            title: text_with("clan_board_page_title", &named),
            description: text_with("clan_public_meta_desc", &named),
            subtitle: if has_clans {
                board.clans.season_name()
            } else {
                text("rpg_public_title")
            },
            icon: if has_clans { "shield" } else { "sparkles" },
            season: has_clans.then(|| Season::of(&board.clans)).flatten(),
            notice,
            ribbon: Ribbon::of(&board.rpg),
            search: asked.q.trim().to_string(),
            active,
            tabs: if open.len() > 1 {
                tabs(&open, active, asked)
            } else {
                Vec::new()
            },
            recap: board
                .rpg
                .raid_recap
                .as_ref()
                .filter(|_| active == RAID)
                .map(RecapShown::of),
            clans: if is_ranking {
                board.ranking(found)
            } else {
                Vec::new()
            },
            scores: if is_ranking {
                rows(&board.clans, found, asked)
            } else {
                Vec::new()
            },
            bets: (active == BETS).then(|| Bets::of(&board.clans, found)),
            debts: board
                .debts()
                .filter(|_| active == DEBTS)
                .map(|debts| DebtsTab::of(debts, found)),
            has_debts: board.debts().is_some(),
            solo: (active == SOLO).then(|| SoloShown::of(&board.rpg, Some(asked))),
            clock_texts: clock_texts(),
            text: said,
            server,
        }
    }
}
