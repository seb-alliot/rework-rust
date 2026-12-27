//! The poles, the grades and the members the chart is made of.
use runique::prelude::*;

/// `/staff/hierarchies/schema`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    pub(super) chief_staff: Option<Chief>,
    #[serde(default)]
    pub hierarchies: Vec<SchemaPole>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Chief {
    pub(super) user_id: Option<String>,
    pub(super) name: Option<String>,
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
    pub(super) responsable: Option<Leader>,
    #[serde(default)]
    pub(super) roles: Vec<SchemaGrade>,
    #[serde(default)]
    pub member_count: usize,
    #[serde(default)]
    pub(super) members: Vec<SchemaMember>,
}

#[derive(Deserialize)]
pub(super) struct Leader {
    pub(super) name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SchemaGrade {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) level: i64,
    #[serde(default)]
    pub(super) is_responsable: bool,
    pub(super) color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SchemaMember {
    pub(super) user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) grade: String,
}

impl SchemaMember {
    pub(super) fn name(&self) -> String {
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
pub(super) fn parent_in<'a>(schema: &Schema, pole: &'a SchemaPole) -> Option<&'a str> {
    let parent = pole.parent_hierarchy_id.as_deref()?;
    let known = schema.hierarchies.iter().any(|each| each.id == parent);
    (known && can_attach(schema, &pole.id, Some(parent))).then_some(parent)
}

/// A grade of a pole and who holds it; without a grade, who holds none of them.
pub(super) struct Rank<'a> {
    pub(super) grade: Option<&'a SchemaGrade>,
    pub(super) members: Vec<&'a SchemaMember>,
}

/// From the highest grade; the last one is there when a member holds none.
pub(super) fn ranks_of(pole: &SchemaPole) -> Vec<Rank<'_>> {
    let grades = pole.roles.iter();
    let mut grades: Vec<_> = grades
        .map(|grade| (grade.name.to_lowercase(), grade))
        .collect();
    grades.sort_by(|(left_name, left), (right_name, right)| {
        let levels = right.level.cmp(&left.level);
        levels.then_with(|| left_name.cmp(right_name))
    });
    let members = pole.members.iter();
    let members: Vec<_> = members
        .map(|member| (member.grade.to_lowercase(), member))
        .collect();
    let holders = |is_held: &dyn Fn(&str) -> bool| {
        let held = members.iter().filter(|(grade, _)| is_held(grade));
        held.map(|(_, member)| *member).collect::<Vec<_>>()
    };
    let mut ranks: Vec<_> = grades
        .iter()
        .map(|(name, grade)| Rank {
            grade: Some(*grade),
            members: holders(&|held| held == name),
        })
        .collect();
    let others = holders(&|held| grades.iter().all(|(name, _)| name != held));
    if !others.is_empty() {
        ranks.push(Rank {
            grade: None,
            members: others,
        });
    }
    ranks
}
