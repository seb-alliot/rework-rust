//! The bosses and the monsters the players fight. A server changes those every
//! server has by making its own version of them.
mod balance;
mod bot_answers;
mod card;
mod form;

use runique::prelude::*;

use self::{card::Card, form::Form};
use super::{
    Known,
    titles::{self, Title},
};
use balance::{FULL_WEIGHT_AT, LEAST_WEIGHT, ScaleOf, scales};
use bot_answers::{Answer, Loot, Monster};
use guild_economy::creatures::bestiary;
use page_difficulties::Preview;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    page::filter_links::FilterLink,
    writing::translated_texts::{text, text_with},
};

/// What a level picked for the creatures would change.
pub const DIFFICULTY: Preview = Preview {
    apply: "eco_bestiary_difficulty_confirm_apply",
    explains: "eco_bestiary_difficulty_confirm_desc",
    count: "eco_difficulty_confirm_count",
    row: "eco_difficulty_preview_row",
    protected: "eco_difficulty_protected_drops",
    applied: "api_ok_apply_rpg_bestiary_difficulty",
    untouched: None,
};

/// What is listed.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bosses,
    Monsters,
    All,
}

impl Kind {
    const ALL: [(&'static str, Self, &'static str); 3] = [
        ("boss", Self::Bosses, "eco_bestiary_filter_boss"),
        ("monster", Self::Monsters, "eco_bestiary_filter_monster"),
        ("all", Self::All, "eco_bestiary_filter_all"),
    ];

    fn asked(kind: Option<&str>) -> (&'static str, Self) {
        let (id, kind, _) = Self::ALL
            .into_iter()
            .find(|(id, ..)| Some(*id) == kind)
            .unwrap_or(Self::ALL[0]);
        (id, kind)
    }

    fn has(self, monster: &Monster) -> bool {
        match self {
            Self::All => true,
            Self::Bosses => monster.is_boss,
            Self::Monsters => !monster.is_boss,
        }
    }
}

#[derive(Serialize)]
pub struct BestiaryTab {
    /// Whether the clans take the points of the fights; `None` without clans.
    clan_bridge: Option<bool>,
    saves_bridge: String,
    scales: Vec<ScaleOf>,
    scale_hint: String,
    filters: Vec<FilterLink>,
    /// The address with what is listed.
    address: String,
    monsters: Vec<Card>,
    new_boss: String,
    new_monster: String,
    exports: String,
    export_name: String,
    import: Import,
    form: Option<Form>,
}

/// For `js/pages/dashboard/economy/rpg.js`.
#[derive(Serialize)]
struct Import {
    address: String,
    question: String,
}

impl BestiaryTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, titles) = tokio::join!(
            read_answer::<Answer>(bestiary::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            titles::saved_titles(known.visit),
        );
        let answer = answer?;
        let (kind_id, kind) = Kind::asked(known.asked.kind.as_deref());
        let address = format!("{}?kind={kind_id}", known.address);
        let form = if known.may_manage {
            Form::asked(&answer.monsters, &titles, &address, known).await
        } else {
            None
        };
        Some(Self {
            clan_bridge: known
                .config
                .clans_enabled
                .then_some(known.config.clan_points_from_rpg),
            saves_bridge: format!("{}/clan-bridge/save", known.home),
            scales: scales(&answer, known),
            scale_hint: format!(
                "{} {}",
                text_with(
                    "eco_difficulty_level_hint",
                    &[("floor", &LEAST_WEIGHT.to_string())],
                ),
                text("eco_difficulty_protected_hint"),
            ),
            filters: Kind::ALL
                .into_iter()
                .map(|(id, other, label)| FilterLink {
                    label: text(label),
                    href: format!("{}?kind={id}", known.address),
                    active: other == kind,
                })
                .collect(),
            monsters: answer
                .monsters
                .iter()
                .filter(|monster| kind.has(monster))
                .map(|monster| {
                    Card::of(monster, &titles, answer.battle_stats_days, &address, known)
                })
                .collect(),
            new_boss: format!("{address}&new=boss"),
            new_monster: format!("{address}&new=monster"),
            exports: format!("{}/monsters/export", known.api),
            export_name: format!("bestiaire-{}.json", Utc::now().format("%Y-%m-%d")),
            import: Import {
                address: format!("{}/monsters/import", known.home),
                question: format!(
                    "{}\n\n{}",
                    text("eco_bestiary_import_confirm_title"),
                    text("eco_bestiary_import_confirm_desc"),
                ),
            },
            address,
            form,
        })
    }
}

fn title_name<'a>(id: &Option<String>, titles: &'a [Title]) -> Option<&'a str> {
    let id = id.as_ref()?;
    let title = titles.iter().find(|title| title.id == *id)?;
    Some(&title.name)
}
