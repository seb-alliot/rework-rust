//! The trees of the chart: by team, by pole or by grade.
use std::collections::{BTreeMap, HashMap};

use super::{
    Card, Member, Node, Section,
    schema::{Rank, Schema, SchemaMember, SchemaPole, in_order, parent_in, ranks_of},
};
use crate::staff_management::{Staff, Tab, address, grades_and_poles::organisation::PoleLook};
use tools::{
    forms::menu_items::MenuItem,
    writing::translated_texts::{text, text_with},
};

/// Writes `card` and its children after it.
pub(super) fn write_card_and_children(card: Card, nodes: &mut Vec<Node>) {
    let mut node = card.node;
    node.opens = !card.children.is_empty();
    nodes.push(node);
    if card.children.is_empty() {
        return;
    }
    for child in card.children {
        write_card_and_children(child, nodes);
    }
    if let Some(last) = nodes.last_mut() {
        last.ends += 1;
    }
}

pub(super) struct Maker<'a> {
    pub(super) staff: &'a Staff,
    pub(super) schema: &'a Schema,
    pub(super) guild_id: &'a str,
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
    pub(super) fn sections(&self, pole: &SchemaPole, kind: &str) -> Vec<Section> {
        let moves = self.staff.rights.writes_grades && kind != "grades";
        let ranks = ranks_of(pole).into_iter();
        ranks.map(|rank| self.section(pole, &rank, moves)).collect()
    }

    fn section(&self, pole: &SchemaPole, rank: &Rank, moves: bool) -> Section {
        let members = rank.members.iter().map(|member| self.member(member));
        let members = members.collect();
        let Some(grade) = rank.grade else {
            return Section {
                id: format!("{}:orphans", pole.id),
                grade: None,
                pole: pole.id.clone(),
                title: text("sm_org_no_grade"),
                color: String::new(),
                is_lead: false,
                members,
                menu: Vec::new(),
                menu_label: String::new(),
            };
        };
        let color = grade.color.as_ref().or(pole.color.as_ref());
        Section {
            id: grade.id.clone(),
            grade: Some(grade.id.clone()),
            pole: pole.id.clone(),
            title: grade.name.clone(),
            color: color.cloned().unwrap_or_default(),
            is_lead: grade.is_responsable,
            members,
            menu: if moves {
                vec![step("sm_org_move_to_pole", "corner-down-right", "grade")]
            } else {
                Vec::new()
            },
            menu_label: text_with("sm_org_menu", &[("name", &grade.name)]),
        }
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

    pub(super) fn by_team(&self) -> Vec<Card> {
        in_order(self.schema)
            .into_iter()
            .map(|pole| self.pole_card(pole, "teams"))
            .collect()
    }

    /// Each pole under its parent; one whose parent is hidden, or which loops
    /// back to itself, stays at the top.
    pub(super) fn by_hierarchy(&self) -> Vec<Card> {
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

    /// The global head of the staff over everything, when there is one.
    pub(super) fn with_chief(&self, cards: Vec<Card>, kind: &str) -> Vec<Card> {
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
    pub(super) fn member_poles(&self) -> BTreeMap<&str, usize> {
        let mut counts = BTreeMap::new();
        for pole in &self.schema.hierarchies {
            for member in &pole.members {
                *counts.entry(member.user_id.as_str()).or_default() += 1;
            }
        }
        counts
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
