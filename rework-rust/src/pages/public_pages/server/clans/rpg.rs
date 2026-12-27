//! `/{guild_id}/rpg`: the raid, then where each clan is in it and in the quests,
//! or the players on their own.
use runique::{axum::extract::Request, prelude::*};

use super::{
    Asked, CLOCK_TEXTS,
    adventures::{QuestBar, QuestShown, RaidBar, RaidShown, SoloShown, Summary, TEXTS, quest_bars},
    amount,
    answer::{Rpg, RpgClan, rpg},
    color_or_usual,
};
use crate::server::{FRAME_TEXTS, GuildInPath, Notice, Server, open_public_page, rendered};
use tools::{
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::{
        kept_texts::{kept_as, kept_lists},
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/public_server/rpg.html";
const OLD_AS: &str = "clans-rpg";
const SOLO: &str = "solo";

const OWN_TEXTS: &[&str] = &[
    "rpg_public_clan_idle",
    "rpg_public_clans_title",
    "rpg_public_mode_clans",
    "rpg_public_quests_title",
    "rpg_public_raid_bar",
    "rpg_public_title",
];

/// What `pages/public_server/rpg.html` shows.
#[derive(Serialize)]
struct RpgPage {
    server: Server,
    title: String,
    notice: Option<Notice>,
    raid: RaidShown,
    /// By clan or alone, when there are clans.
    modes: Vec<PageTab>,
    solo: Option<SoloShown>,
    quests: Vec<QuestShown>,
    summary: Summary,
    clans: Vec<ClanRow>,
    clock_texts: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ClanRow {
    name: String,
    color: String,
    members: String,
    raid: Option<RaidBar>,
    quests: Vec<QuestBar>,
    is_idle: bool,
}

impl RpgClan {
    /// The raid first, a boss down before one still fought, then the quests.
    fn progress(&self) -> f64 {
        let raid = self.raid.as_ref().map_or(0.0, |raid| {
            if raid.defeated {
                1.0
            } else if raid.total > 0.0 {
                1.0 - raid.remaining / raid.total
            } else {
                0.0
            }
        });
        let quests = self.quests.iter().filter(|quest| quest.target > 0.0);
        raid + quests
            .map(|quest| (quest.current / quest.target).min(1.0))
            .sum::<f64>()
    }

    fn shown(&self, rpg: &Rpg, quests: &[QuestShown]) -> ClanRow {
        let raid = rpg.raid_of_clans().map(|_| RaidBar::of(self.raid.as_ref()));
        ClanRow {
            name: self.name.clone(),
            color: color_or_usual(self.role_color.as_deref()),
            members: text_with(
                "rpg_public_members",
                &[("count", &amount(self.member_count as f64))],
            ),
            is_idle: raid.is_none() && quests.is_empty(),
            raid,
            quests: quest_bars(&self.quests, quests),
        }
    }
}

pub async fn quests_and_raid(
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
    let answer = rpg(&parts, &guild_id).await;
    let page = RpgPage::of(guild_id, answer, asked.mode == SOLO);
    let request = Request::from_parts(parts, body);
    rendered(request, TEMPLATE, "rpg", &page).await
}

/// By clan, or alone.
fn modes(is_solo: bool) -> Vec<PageTab> {
    [
        ("clans", "rpg_public_mode_clans", !is_solo),
        (SOLO, "rpg_public_mode_solo", is_solo),
    ]
    .into_iter()
    .map(|(mode, name, active)| PageTab {
        label: text(name),
        icon: "",
        href: query_of(&[("mode", mode)]),
        active,
    })
    .collect()
}

impl RpgPage {
    fn of(guild_id: String, answer: Result<Rpg, StatusCode>, asks_solo: bool) -> Self {
        let title = text("rpg_public_title");
        // Out of reach and off aren't the same: no setting mends the first.
        let (mut answer, notice) = match answer {
            Ok(answer) if answer.enabled => (answer, None),
            Ok(answer) => {
                let closed = Notice::new("lock", title.clone(), text("rpg_public_disabled"));
                (answer, Some(closed))
            }
            Err(_) => {
                let failed = Notice::failure(title.clone(), text("rpg_public_unavailable"));
                (Rpg::default(), Some(failed))
            }
        };
        let server = Server::of(guild_id, answer.guild_name.take(), answer.guild_icon.take());
        answer
            .clans
            .sort_by(|a, b| b.progress().total_cmp(&a.progress()));
        let is_solo = asks_solo || !answer.clans_enabled;
        let quests: Vec<_> = answer.quests.iter().map(QuestShown::of).collect();
        let clans = answer.clans.iter();
        let clans = clans.map(|clan| clan.shown(&answer, &quests)).collect();
        Self {
            title: if server.name.is_empty() {
                title
            } else {
                format!("{} - {title}", server.name)
            },
            server,
            notice,
            raid: RaidShown::of(answer.raid.as_ref()),
            modes: if answer.clans_enabled {
                modes(is_solo)
            } else {
                Vec::new()
            },
            solo: is_solo.then(|| SoloShown::of(&answer, None)),
            summary: answer.summary(),
            quests,
            clans,
            clock_texts: kept_as(CLOCK_TEXTS),
            text: kept_lists(&[TEXTS, FRAME_TEXTS, OWN_TEXTS]),
        }
    }
}
