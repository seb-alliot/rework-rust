//! The chart of the staff, as `orgChartModel.ts` builds it: the poles, the
//! teams or the grades, each a tree of cards; `canvas.rs` places the same poles
//! freely. `org_chart.js` shows the organisation and the layout picked, moves
//! the cards and exports them.
mod export;
mod grade_ladder;
mod maker;
mod schema;

use std::collections::BTreeMap;

use runique::prelude::*;

use crate::staff_management::{Staff, as_json, grades_and_poles::organisation::PoleLook, here};
use export::Export;
use maker::{Maker, write_card_and_children};
use tools::forms::menu_items::MenuItem;

pub use schema::{Schema, SchemaPole, can_attach, in_order};

/// As `components/staff/org_chart.html` takes it.
#[derive(Serialize)]
pub struct Chart {
    is_empty: bool,
    /// The organisations, each a list of cards drawn as a tree.
    trees: Vec<Tree>,
    /// Whether the member reorganises poles and grades, members.
    moves_grades: bool,
    moves_members: bool,
    /// What `org_chart.js` moves: the poles, their grades, who is where.
    poles: String,
    order: String,
    /// Where the forms are sent.
    here: String,
    /// The rows of the spreadsheet export.
    rows: String,
}

#[derive(Serialize)]
struct Tree {
    kind: &'static str,
    nodes: Vec<Node>,
}

/// A card, followed by its children: `opens` when it has some, `ends` the
/// branches closed after it.
#[derive(Serialize)]
struct Node {
    id: String,
    kind: &'static str,
    pole: Option<String>,
    title: String,
    description: String,
    look: Option<PoleLook>,
    color: String,
    responsable: String,
    count: Option<usize>,
    count_label: String,
    sections: Vec<Section>,
    menu: Vec<MenuItem>,
    menu_label: String,
    opens: bool,
    ends: usize,
}

#[derive(Serialize)]
struct Section {
    id: String,
    grade: Option<String>,
    pole: String,
    title: String,
    color: String,
    is_lead: bool,
    members: Vec<Member>,
    menu: Vec<MenuItem>,
    menu_label: String,
}

#[derive(Serialize)]
struct Member {
    id: String,
    name: String,
    initial: String,
    avatar_url: Option<String>,
    /// Their file, for who sees the members.
    file: Option<String>,
    open_label: String,
    menu: Vec<MenuItem>,
    menu_label: String,
}

/// What `org_chart.js` moves.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moved<'a> {
    poles: Vec<MovedPole<'a>>,
    /// In how many poles each member is.
    member_poles: BTreeMap<&'a str, usize>,
}

#[derive(Serialize)]
struct MovedPole<'a> {
    id: &'a str,
    name: &'a str,
    color: Option<&'a str>,
    parent: Option<&'a str>,
    sort: i64,
    grades: Vec<MovedGrade<'a>>,
}

#[derive(Serialize)]
struct MovedGrade<'a> {
    id: &'a str,
    name: &'a str,
    color: Option<&'a str>,
}

impl<'a> MovedPole<'a> {
    fn of(pole: &'a SchemaPole) -> Self {
        let grades = pole.roles.iter().map(|grade| MovedGrade {
            id: &grade.id,
            name: &grade.name,
            color: grade.color.as_deref(),
        });
        Self {
            id: &pole.id,
            name: &pole.name,
            color: pole.color.as_deref(),
            parent: pole.parent_hierarchy_id.as_deref(),
            sort: pole.sort_order.unwrap_or_default(),
            grades: grades.collect(),
        }
    }
}

/// A card before it is laid out.
struct Card {
    node: Node,
    level: i64,
    children: Vec<Card>,
}

impl Chart {
    pub fn of(staff: &Staff, schema: &Schema, guild_id: &str, order: String) -> Self {
        let made = Maker {
            staff,
            schema,
            guild_id,
        };
        let trees = [
            ("hierarchy", made.by_hierarchy()),
            ("teams", made.by_team()),
            ("grades", made.by_grade()),
        ]
        .into_iter()
        .map(|(kind, cards)| {
            let mut nodes = Vec::new();
            for card in made.with_chief(cards, kind) {
                write_card_and_children(card, &mut nodes);
            }
            Tree { kind, nodes }
        })
        .collect();
        // In the bot's order, as the dialog of a move lists them.
        let poles = schema.hierarchies.iter().map(MovedPole::of).collect();
        let moved = Moved {
            poles,
            member_poles: made.member_poles(),
        };
        Self {
            is_empty: schema.hierarchies.is_empty(),
            trees,
            moves_grades: staff.rights.writes_grades,
            moves_members: staff.rights.writes_directory,
            poles: as_json(&moved),
            order,
            here: here(guild_id),
            rows: as_json(&Export::of(schema)),
        }
    }
}
