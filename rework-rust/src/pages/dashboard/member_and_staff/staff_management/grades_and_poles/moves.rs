//! What a drag moves in the staff: a grade to another weight or pole, a pole to another
//! place, a member to another grade. As `staffStore.svelte.ts` does it, one write after
//! the other.
use std::collections::HashMap;

use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::organisation::{Grade, Organisation};
use crate::staff_management::chart_views::chart::{Schema, SchemaPole, can_attach, in_order};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{staff::answers::answer_of_write, visit::member_visit::Visit};
use guild_staff::{
    organisation::{
        grade_changes,
        pole_changes::{self, pole_members},
    },
    team::member_changes,
};
use tools::answers::route_answers::{path_of, path_with};

/// How far apart the weights are written again, when there is no room left.
const WEIGHT_STEP: i64 = 10;

/// The weights a move changes, and the grades in their new order.
struct Placed<'a> {
    levels: HashMap<&'a str, i64>,
    order: Vec<&'a Grade>,
}

/// Puts the grade `id` before `before`, or under the last one of `pole`; no pole for
/// `None`. Nothing is written when it stays where it is.
pub async fn move_grade(
    visit: &Visit,
    organisation: &Organisation,
    id: &str,
    before: Option<&str>,
    pole: Option<&str>,
) -> Result<(), Failure> {
    let Some(moved) = organisation.grades.iter().find(|grade| grade.id == id) else {
        return Ok(());
    };
    let changes_pole = moved.hierarchy_id.as_deref() != pole;
    let Some(placed) = placed(&organisation.grades, moved, before, pole, changes_pole) else {
        return Ok(());
    };
    for grade in &placed.order {
        let mut change = Map::new();
        if let Some(level) = placed.levels.get(grade.id.as_str()) {
            change.insert("level".into(), json!(level));
        }
        if changes_pole && grade.id == id {
            change.insert("hierarchyId".into(), json!(pole));
        }
        if !change.is_empty() {
            let body = JsonBody(Value::Object(change));
            answer_of_write(async {
                let role = path_with("role_id", &grade.id)?;
                grade_changes::change(visit.engine(), visit.member.clone(), role, body).await
            })
            .await?;
        }
    }
    // The order of equal weights follows the one shown.
    let level_of = |grade: &Grade| {
        let new = placed.levels.get(grade.id.as_str()).copied();
        new.unwrap_or_else(|| grade.level.unwrap_or_default())
    };
    let mut ordered = placed.order.clone();
    ordered.sort_by_key(|grade| std::cmp::Reverse(level_of(grade)));
    let ids: Vec<&str> = ordered.iter().map(|grade| grade.id.as_str()).collect();
    let body = JsonBody(json!({ "orderedRoleIds": ids }));
    answer_of_write(async {
        grade_changes::reorder(visit.engine(), visit.member.clone(), body).await
    })
    .await
    .map(|_| ())
}

/// A weight between its neighbours, or all of them again. `None` when nothing moves.
fn placed<'a>(
    grades: &'a [Grade],
    moved: &'a Grade,
    before: Option<&str>,
    pole: Option<&str>,
    changes_pole: bool,
) -> Option<Placed<'a>> {
    let level = |grade: &Grade| grade.level.unwrap_or_default();
    let from = grades.iter().position(|grade| grade.id == moved.id)?;
    let mut order: Vec<&Grade> = grades.iter().filter(|grade| grade.id != moved.id).collect();
    let at = match before {
        Some(before) => Some(order.iter().position(|grade| grade.id == before)?),
        None => order
            .iter()
            .rposition(|grade| grade.hierarchy_id.as_deref() == pole)
            .map(|last| last + 1),
    };
    let mut levels = HashMap::new();
    let Some(at) = at else {
        // In an empty pole, the grade keeps its weight.
        return changes_pole.then(|| Placed {
            levels,
            order: grades.iter().collect(),
        });
    };
    if at == from && !changes_pole {
        return None;
    }
    let above = at.checked_sub(1).map(|above| level(order[above]));
    let below = order.get(at).map(|below| level(below));
    let high = above
        .or(below.map(|below| below + 2 * WEIGHT_STEP))
        .unwrap_or_else(|| level(moved));
    let low = below.unwrap_or_else(|| Ord::max(0, high - 2 * WEIGHT_STEP));
    order.insert(at, moved);
    if high - low >= 2 {
        levels.insert(moved.id.as_str(), (high + low).div_euclid(2));
    } else {
        for (weight, grade) in (1_i64..).zip(order.iter().rev()) {
            let weight = weight * WEIGHT_STEP;
            if weight != level(grade) {
                levels.insert(grade.id.as_str(), weight);
            }
        }
    }
    Some(Placed { levels, order })
}

/// Puts the pole `id` under `parent`, before `before` or last: its new siblings are
/// numbered again.
pub async fn move_pole(
    visit: &Visit,
    schema: &Schema,
    id: &str,
    parent: Option<&str>,
    before: Option<&str>,
) -> Result<(), Failure> {
    let poles = in_order(schema);
    let Some(moved) = poles.iter().copied().find(|pole| pole.id == id) else {
        return Ok(());
    };
    if !can_attach(schema, id, parent) {
        return Ok(());
    }
    let parent_of = |pole: &SchemaPole| pole.parent_hierarchy_id.as_deref() == parent;
    let mut siblings: Vec<&SchemaPole> = poles
        .iter()
        .copied()
        .filter(|pole| pole.id != id && parent_of(pole))
        .collect();
    let at = before.and_then(|before| siblings.iter().position(|pole| pole.id == before));
    siblings.insert(at.unwrap_or(siblings.len()), moved);
    for (place, pole) in (0_i64..).zip(siblings) {
        let mut change = Map::new();
        if pole.sort_order.unwrap_or_default() != place {
            change.insert("sortOrder".into(), json!(place));
        }
        if pole.id == id && !parent_of(pole) {
            change.insert("parentHierarchyId".into(), json!(parent));
        }
        if !change.is_empty() {
            answer_of_write(async {
                let named = path_with("pole_id", &pole.id)?;
                let (engine, member) = (visit.engine(), visit.member.clone());
                let body = JsonBody(Value::Object(change));
                pole_changes::change(engine, member, named, body).await
            })
            .await?;
        }
    }
    Ok(())
}

/// Gives a member `grade` in `pole`, out of `from`, the pole they were shown in: their
/// own grade changes too, or the sync from Discord would bring them back.
pub async fn move_member(
    visit: &Visit,
    user_id: &str,
    from: &str,
    pole: &str,
    grade: &str,
) -> Result<(), Failure> {
    let writer = || (visit.engine(), visit.member.clone());
    answer_of_write(async {
        let account = path_with("user_id", user_id)?;
        let (engine, member) = writer();
        let body = JsonBody(json!({ "grade": grade }));
        member_changes::change(engine, member, account, body).await
    })
    .await?;
    answer_of_write(async {
        let account = path_with("user_id", user_id)?;
        let (engine, member) = writer();
        let body = JsonBody(json!({ "hierarchyId": pole, "grade": grade }));
        pole_members::add(engine, member, account, body).await
    })
    .await?;
    if from != pole {
        answer_of_write(async {
            let place = path_of(json!({ "user_id": user_id, "pole_id": from }))?;
            let (engine, member) = writer();
            pole_members::remove(engine, member, place).await
        })
        .await?;
    }
    Ok(())
}
