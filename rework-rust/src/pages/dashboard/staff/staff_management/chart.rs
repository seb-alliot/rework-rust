//! The chart of the staff, as `orgChartModel.ts` builds it: the poles, the
//! teams or the grades, each a tree of cards; `canvas.rs` places the same poles
//! freely. `org_chart.js` shows the organisation and the layout picked, moves
//! the cards and exports them.
use std::collections::HashMap;

use runique::prelude::serde_json::{self, json};
use runique::prelude::*;

use super::{Staff, Tab, address, here, organisation::PoleLook};
use crate::pages::dashboard::shared::{
    menu_items::MenuItem,
    translated_texts::{text, text_with},
};

/// `/staff/hierarchies/schema`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    chief_staff: Option<Chief>,
    #[serde(default)]
    pub hierarchies: Vec<SchemaPole>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chief {
    user_id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaPole {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i64>,
    pub parent_hierarchy_id: Option<String>,
    responsable: Option<Leader>,
    #[serde(default)]
    roles: Vec<SchemaGrade>,
    #[serde(default)]
    pub member_count: usize,
    #[serde(default)]
    members: Vec<SchemaMember>,
}

#[derive(Deserialize)]
struct Leader {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaGrade {
    id: String,
    name: String,
    #[serde(default)]
    level: i64,
    #[serde(default)]
    is_responsable: bool,
    color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaMember {
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    grade: String,
}

impl SchemaMember {
    fn name(&self) -> String {
        [&self.display_name, &self.username]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .unwrap_or(&self.user_id)
            .clone()
    }
}

/// The poles in the order of the chart: by `sortOrder`, then by name.
pub fn in_order(schema: &Schema) -> Vec<&SchemaPole> {
    let mut poles: Vec<_> = schema.hierarchies.iter().collect();
    poles.sort_by_key(|pole| {
        (
            pole.sort_order.unwrap_or_default(),
            pole.name.to_lowercase(),
        )
    });
    poles
}

/// False when `parent` is the pole itself or one of its own.
pub fn can_attach(schema: &Schema, id: &str, parent: Option<&str>) -> bool {
    let mut seen = Vec::new();
    let mut cursor = parent;
    while let Some(at) = cursor {
        if at == id {
            return false;
        }
        if seen.contains(&at) {
            break;
        }
        seen.push(at);
        cursor = schema
            .hierarchies
            .iter()
            .find(|pole| pole.id == at)
            .and_then(|pole| pole.parent_hierarchy_id.as_deref());
    }
    true
}

/// The parent `pole` is drawn under: none when it is hidden, or when it loops
/// back to the pole.
fn parent_in<'a>(schema: &Schema, pole: &'a SchemaPole) -> Option<&'a str> {
    let parent = pole.parent_hierarchy_id.as_deref()?;
    let known = schema.hierarchies.iter().any(|each| each.id == parent);
    (known && can_attach(schema, &pole.id, Some(parent))).then_some(parent)
}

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
                laid_out(card, &mut nodes);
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

/// Writes `card` and its children after it.
fn laid_out(card: Card, nodes: &mut Vec<Node>) {
    let mut node = card.node;
    node.opens = !card.children.is_empty();
    nodes.push(node);
    if card.children.is_empty() {
        return;
    }
    for child in card.children {
        laid_out(child, nodes);
    }
    if let Some(last) = nodes.last_mut() {
        last.ends += 1;
    }
}

struct Maker<'a> {
    staff: &'a Staff,
    schema: &'a Schema,
    guild_id: &'a str,
}

impl Maker<'_> {
    fn member(&self, member: &SchemaMember) -> Member {
        let name = member.name();
        let sees = self.staff.rights.sees_directory;
        Member {
            id: member.user_id.clone(),
            initial: name
                .chars()
                .next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            avatar_url: member.avatar_url.clone(),
            file: sees
                .then(|| address(self.guild_id, Tab::Members, &[("member", &member.user_id)])),
            open_label: text_with("sm_org_open_member", &[("name", &name)]),
            menu: if self.staff.rights.writes_directory {
                vec![step("sm_org_move_to_grade", "corner-down-right", "member")]
            } else {
                Vec::new()
            },
            menu_label: text_with("sm_org_menu", &[("name", &name)]),
            name,
        }
    }

    /// The grades of `pole`, from the highest, then who holds none of them.
    fn sections(&self, pole: &SchemaPole, kind: &str) -> Vec<Section> {
        let mut grades: Vec<_> = pole.roles.iter().collect();
        grades.sort_by(|left, right| {
            right
                .level
                .cmp(&left.level)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        let moves = self.staff.rights.writes_grades && kind != "grades";
        let mut sections: Vec<_> = grades
            .iter()
            .map(|grade| Section {
                id: grade.id.clone(),
                grade: Some(grade.id.clone()),
                pole: pole.id.clone(),
                title: grade.name.clone(),
                color: grade
                    .color
                    .clone()
                    .or_else(|| pole.color.clone())
                    .unwrap_or_default(),
                is_lead: grade.is_responsable,
                members: pole
                    .members
                    .iter()
                    .filter(|member| member.grade.to_lowercase() == grade.name.to_lowercase())
                    .map(|member| self.member(member))
                    .collect(),
                menu: if moves {
                    vec![step("sm_org_move_to_pole", "corner-down-right", "grade")]
                } else {
                    Vec::new()
                },
                menu_label: text_with("sm_org_menu", &[("name", &grade.name)]),
            })
            .collect();
        let orphans: Vec<_> = pole
            .members
            .iter()
            .filter(|member| {
                !grades
                    .iter()
                    .any(|grade| grade.name.to_lowercase() == member.grade.to_lowercase())
            })
            .collect();
        if !orphans.is_empty() {
            sections.push(Section {
                id: format!("{}:orphans", pole.id),
                grade: None,
                pole: pole.id.clone(),
                title: text("sm_org_no_grade"),
                color: String::new(),
                is_lead: false,
                members: orphans
                    .into_iter()
                    .map(|member| self.member(member))
                    .collect(),
                menu: Vec::new(),
                menu_label: String::new(),
            });
        }
        sections
    }

    fn pole_card(&self, pole: &SchemaPole, kind: &str) -> Card {
        let moves = self.staff.rights.writes_grades && kind == "hierarchy";
        Card {
            node: Node {
                id: pole.id.clone(),
                kind: "pole",
                pole: Some(pole.id.clone()),
                title: pole.name.clone(),
                description: pole.description.clone().unwrap_or_default(),
                look: Some(PoleLook::of(
                    &pole.name,
                    pole.icon.as_deref(),
                    pole.color.as_deref(),
                )),
                color: pole.color.clone().unwrap_or_default(),
                responsable: pole
                    .responsable
                    .as_ref()
                    .and_then(|leader| leader.name.clone())
                    .unwrap_or_default(),
                count: Some(pole.members.len()),
                count_label: text_with(
                    "sm_org_members",
                    &[("count", &pole.members.len().to_string())],
                ),
                sections: self.sections(pole, kind),
                menu: if moves {
                    vec![
                        step("sm_org_move_before", "arrow-left", "before"),
                        step("sm_org_move_after", "arrow-right", "after"),
                        step("sm_org_move_attach", "corner-down-right", "attach"),
                    ]
                } else {
                    Vec::new()
                },
                menu_label: text_with("sm_org_menu", &[("name", &pole.name)]),
                opens: false,
                ends: 0,
            },
            level: 0,
            children: Vec::new(),
        }
    }

    fn by_team(&self) -> Vec<Card> {
        in_order(self.schema)
            .into_iter()
            .map(|pole| self.pole_card(pole, "teams"))
            .collect()
    }

    /// Each pole under its parent; one whose parent is hidden, or which loops
    /// back to itself, stays at the top.
    fn by_hierarchy(&self) -> Vec<Card> {
        let poles = in_order(self.schema);
        let mut cards: HashMap<&str, Card> = poles
            .iter()
            .map(|pole| (pole.id.as_str(), self.pole_card(pole, "hierarchy")))
            .collect();
        // The deepest first, so that a card holds its children when it is moved.
        let depth = |pole: &SchemaPole| {
            let mut depth = 0;
            let mut cursor = parent_in(self.schema, pole);
            while let Some(at) = cursor {
                depth += 1;
                cursor = poles
                    .iter()
                    .find(|each| each.id == at)
                    .and_then(|each| parent_in(self.schema, each));
            }
            depth
        };
        let mut deepest: Vec<_> = poles.iter().enumerate().collect();
        deepest.sort_by_key(|(index, pole)| (std::cmp::Reverse(depth(pole)), *index));
        for (_, pole) in &deepest {
            if let Some(parent) = parent_in(self.schema, pole) {
                let card = cards
                    .remove(pole.id.as_str())
                    .expect("each pole has a card");
                let holder = cards.get_mut(parent).expect("the parent is placed after");
                holder.children.push(card);
            }
        }
        // Children in the order of the chart.
        fn sort(card: &mut Card, poles: &[&SchemaPole]) {
            let rank = |id: &str| poles.iter().position(|pole| pole.id == id);
            card.children.sort_by_key(|child| rank(&child.node.id));
            for child in &mut card.children {
                sort(child, poles);
            }
        }
        let mut roots: Vec<_> = poles
            .iter()
            .filter_map(|pole| cards.remove(pole.id.as_str()))
            .collect();
        for root in &mut roots {
            sort(root, &poles);
        }
        roots
    }

    /// A card a grade, from the highest; one name gathers its poles.
    fn by_grade(&self) -> Vec<Card> {
        let mut groups: Vec<(String, Card)> = Vec::new();
        for pole in in_order(self.schema) {
            for mut section in self.sections(pole, "grades") {
                let level = section
                    .grade
                    .as_deref()
                    .and_then(|id| pole.roles.iter().find(|grade| grade.id == id))
                    .map_or(-1, |grade| grade.level);
                let key = section.title.to_lowercase();
                let at = match groups.iter().position(|(each, _)| *each == key) {
                    Some(at) => at,
                    None => {
                        groups.push((
                            key.clone(),
                            Card {
                                node: Node {
                                    id: format!("grade:{key}"),
                                    kind: "grade",
                                    pole: None,
                                    title: section.title.clone(),
                                    description: String::new(),
                                    look: None,
                                    color: section.color.clone(),
                                    responsable: String::new(),
                                    count: Some(0),
                                    count_label: String::new(),
                                    sections: Vec::new(),
                                    menu: Vec::new(),
                                    menu_label: String::new(),
                                    opens: false,
                                    ends: 0,
                                },
                                level,
                                children: Vec::new(),
                            },
                        ));
                        groups.len() - 1
                    }
                };
                let card = &mut groups[at].1;
                card.level = card.level.max(level);
                section.title = pole.name.clone();
                section.color = pole.color.clone().unwrap_or_default();
                let count = card.node.count.unwrap_or_default() + section.members.len();
                card.node.count = Some(count);
                card.node.sections.push(section);
            }
        }
        let mut ladder: Vec<_> = groups.into_iter().map(|(_, card)| card).collect();
        ladder.sort_by(|left, right| {
            right.level.cmp(&left.level).then_with(|| {
                left.node
                    .title
                    .to_lowercase()
                    .cmp(&right.node.title.to_lowercase())
            })
        });
        for card in &mut ladder {
            let count = card.node.count.unwrap_or_default().to_string();
            card.node.count_label = text_with("sm_org_members", &[("count", &count)]);
        }
        // Each grade over the next one.
        let mut chain: Option<Card> = None;
        while let Some(mut card) = ladder.pop() {
            card.children.extend(chain.take());
            chain = Some(card);
        }
        chain.into_iter().collect()
    }

    /// The global head of the staff over everything, when there is one.
    fn with_chief(&self, cards: Vec<Card>, kind: &str) -> Vec<Card> {
        let Some(chief) = self.schema.chief_staff.as_ref() else {
            return cards;
        };
        if chief.name.is_none() && chief.user_id.is_none() {
            return cards;
        }
        let title = chief
            .name
            .clone()
            .unwrap_or_else(|| text("staff_orgchart_unknown_name"));
        vec![Card {
            node: Node {
                id: format!("chief-{kind}"),
                kind: "chief",
                pole: None,
                description: text("staff_orgchart_global_chief"),
                look: Some(PoleLook::of(
                    &title,
                    Some("crown"),
                    Some("var(--warning-color, var(--primary-color))"),
                )),
                title,
                color: String::new(),
                responsable: String::new(),
                count: None,
                count_label: String::new(),
                sections: Vec::new(),
                menu: Vec::new(),
                menu_label: String::new(),
                opens: false,
                ends: 0,
            },
            level: 0,
            children: cards,
        }]
    }

    /// In how many poles each member is.
    fn member_poles(&self) -> HashMap<&str, usize> {
        let mut counts = HashMap::new();
        for pole in &self.schema.hierarchies {
            for member in &pole.members {
                *counts.entry(member.user_id.as_str()).or_default() += 1;
            }
        }
        counts
    }

    /// A row a person and a pole; empty grades stay in the file.
    fn rows(&self) -> serde_json::Value {
        let columns = [
            "sm_org_col_pole",
            "sm_org_col_parent",
            "sm_org_col_grade",
            "sm_org_col_member",
            "sm_org_col_id",
        ]
        .map(text);
        let poles = in_order(self.schema);
        let mut rows = Vec::new();
        for pole in &poles {
            let parent = poles
                .iter()
                .find(|each| Some(&each.id) == pole.parent_hierarchy_id.as_ref())
                .map(|each| each.name.clone())
                .unwrap_or_default();
            for section in self.sections(pole, "rows") {
                let row = |member: &str, id: &str| {
                    let cells = [pole.name.as_str(), &parent, &section.title, member, id];
                    columns
                        .iter()
                        .cloned()
                        .zip(cells.map(serde_json::Value::from))
                        .collect::<serde_json::Map<_, _>>()
                };
                if section.members.is_empty() {
                    rows.push(row("", ""));
                }
                for member in &section.members {
                    rows.push(row(&member.name, &member.id));
                }
            }
        }
        json!({
            "rows": rows,
            "file": text("sm_org_export_file"),
            "sheet": text("sm_tab_org"),
        })
    }
}

fn step(label: &str, icon: &'static str, step: &'static str) -> MenuItem {
    MenuItem {
        label: text(label),
        icon,
        step,
        ..Default::default()
    }
}
