//! The chart by grade: one card over the next.
use super::{Card, Node, Section, maker::Maker, schema::in_order};
use tools::writing::translated_texts::text_with;

impl Maker<'_> {
    /// A card a grade, from the highest; one name gathers its poles.
    pub(super) fn by_grade(&self) -> Vec<Card> {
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
                        groups.push((key.clone(), grade_card(&key, &section, level)));
                        groups.len() - 1
                    }
                };
                let card = &mut groups[at].1;
                card.level = card.level.max(level);
                section.title.clone_from(&pole.name);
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
}

/// The card of a grade before its poles are put in it; `key` is its name in lowercase.
fn grade_card(key: &str, section: &Section, level: i64) -> Card {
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
    }
}
