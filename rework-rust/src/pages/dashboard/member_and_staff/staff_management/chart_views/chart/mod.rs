//! The chart of the staff, as `orgChartModel.ts` builds it: the poles, the
//! teams or the grades, each a tree of cards; `canvas.rs` places the same poles
//! freely. `org_chart.js` shows the organisation and the layout picked, moves
//! the cards and exports them.
mod maker;
mod schema;

use runique::prelude::{serde_json::json, *};

use crate::staff_management::{Staff, grades_and_poles::organisation::PoleLook, here};
use maker::{Maker, write_card_and_children};
use pages_core::dashboard::shared::forms::menu_items::MenuItem;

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
        let member_poles = made.member_poles();
        // In the bot's order, as the dialog of a move lists them.
        let poles: Vec<_> = schema
            .hierarchies
            .iter()
            .map(|pole| {
                json!({
                    "id": pole.id,
                    "name": pole.name,
                    "color": pole.color,
                    "parent": pole.parent_hierarchy_id,
                    "sort": pole.sort_order.unwrap_or_default(),
                    "grades": pole.roles.iter().map(|grade| json!({"id": grade.id, "name": grade.name, "color": grade.color})).collect::<Vec<_>>(),
                })
            })
            .collect();
        Self {
            is_empty: schema.hierarchies.is_empty(),
            trees,
            moves_grades: staff.rights.writes_grades,
            moves_members: staff.rights.writes_directory,
            poles: json!({"poles": poles, "memberPoles": member_poles}).to_string(),
            order,
            here: here(guild_id),
            rows: made.rows().to_string(),
        }
    }
}
