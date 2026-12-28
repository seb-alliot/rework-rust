//! The bosses and the monsters the players fight. A server changes those every
//! server has by making its own version of them.
mod balance;
mod bot_answers;
mod card;
mod form;

use runique::prelude::*;

use self::{card::Card, form::Form};
use super::{
    Asked, Known,
    prizes::{only_if, saved_items},
    titles::{self, Title, saved_titles},
};
use balance::{FULL_WEIGHT_AT, LEAST_WEIGHT, ScaleOf, scales};
use bot_answers::{Answer, Loot, Monster};
use dashboard_frame::{
    economy::game_items::Item,
    visit::{member_visit::Visit, server_choices},
};
use guild_economy::creatures::bestiary;
use page_difficulties::Preview;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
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
pub struct BestiaryTab<'a> {
    /// Whether the clans take the points of the fights; `None` without clans.
    clan_bridge: Option<bool>,
    saves_bridge: String,
    scales: Vec<ScaleOf>,
    scale_hint: String,
    filters: Vec<FilterLink>,
    /// The address with what is listed.
    address: String,
    monsters: Vec<Card<'a>>,
    new_boss: String,
    new_monster: String,
    exports: String,
    export_name: String,
    import: Import,
    form: Option<Form<'a>>,
}

/// For `pages/dashboard/economy/rpg/rpg.js`.
#[derive(Serialize)]
struct Import {
    address: String,
    question: String,
}

/// What this tab reads.
pub struct Read {
    answer: Answer,
    titles: Vec<Title>,
    /// The next two for the form only.
    items: Vec<Item>,
    roles: Vec<Choice>,
}

impl Read {
    pub async fn of(visit: &Visit, asked: &Asked) -> Option<Self> {
        let is_writing = asked.is_writing();
        let (answer, titles, items, roles) = tokio::join!(
            read_answer(bestiary::read(visit.engine(), visit.member.clone())),
            saved_titles(visit),
            only_if(is_writing, saved_items(visit)),
            only_if(is_writing, server_choices::roles(visit)),
        );
        Some(Self {
            answer: answer?,
            titles,
            items,
            roles: roles.unwrap_or_default(),
        })
    }

    /// The one the address asks for.
    pub fn form<'a>(&'a self, known: &Known) -> Option<Form<'a>> {
        let asked = known.asked;
        let edited = asked.edit.as_deref().and_then(|id| {
            let mut monsters = self.answer.monsters.iter();
            monsters.find(|monster| monster.id == id)
        });
        let is_written = known.may_manage && (edited.is_some() || asked.new.is_some());
        is_written.then(|| Form::of(edited, self, known))
    }
}

/// The address with what is listed.
fn listed_at(known: &Known) -> (String, Kind) {
    let (id, kind) = Kind::asked(known.asked.kind.as_deref());
    (format!("{}?kind={id}", known.address), kind)
}

impl<'a> BestiaryTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let answer = &read.answer;
        let titles = titles::by_id(&read.titles);
        let (address, kind) = listed_at(known);
        Self {
            clan_bridge: known
                .config
                .clans_enabled
                .then_some(known.config.clan_points_from_rpg),
            saves_bridge: format!("{}/clan-bridge/save", known.home),
            scales: scales(answer, known),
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
            form: read.form(known),
        }
    }
}
