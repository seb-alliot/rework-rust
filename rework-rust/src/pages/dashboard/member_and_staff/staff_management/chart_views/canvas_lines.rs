//! The lines of the canvas: from a pole to its parent, and those that were drawn.
use std::collections::HashSet;

use runique::prelude::*;

use super::{
    canvas::{CARD_HEIGHT, CARD_WIDTH, SavedLink, Spot},
    chart::SchemaPole,
};
use tools::writing::translated_texts::text;

const OCHRE: &str = "#c9a227";

#[derive(Serialize)]
pub(super) struct Edge {
    key: String,
    path: String,
    color: &'static str,
    dash: &'static str,
    from: String,
    to: String,
    /// The saved line it draws; none for a pole's parent.
    link: Option<String>,
    title: String,
}

/// The lines from the poles to their parents, then the saved ones; those of a pole
/// that is gone aren't drawn.
pub(super) fn edges(
    poles: &[SchemaPole],
    links: &[SavedLink],
    spot: impl Fn(&str) -> Spot,
) -> Vec<Edge> {
    let known: HashSet<_> = poles.iter().map(|pole| pole.id.as_str()).collect();
    let parents = poles.iter().filter_map(|pole| {
        let parent = pole.parent_hierarchy_id.as_deref()?;
        known.contains(parent).then(|| Edge {
            key: format!("p:{}", pole.id),
            path: path(spot(parent), spot(&pole.id)),
            color: "var(--primary-color)",
            dash: "",
            from: parent.to_string(),
            to: pole.id.clone(),
            link: None,
            title: text("sm_canvas_detach"),
        })
    });
    let drawn = links
        .iter()
        .filter(|link| known.contains(link.from.as_str()) && known.contains(link.to.as_str()))
        .map(|link| {
            let (color, dash) = match link.style.as_str() {
                "dashed" => ("var(--on-surface-variant)", "6 6"),
                _ => (OCHRE, ""),
            };
            Edge {
                key: link.id.clone(),
                path: path(spot(&link.from), spot(&link.to)),
                color,
                dash,
                from: link.from.clone(),
                to: link.to.clone(),
                link: Some(link.id.clone()),
                title: text("sm_canvas_remove_link"),
            }
        });
    parents.chain(drawn).collect()
}

/// From the bottom of the upper card to the top of the lower one; side by side
/// when they are level.
fn path(from: Spot, to: Spot) -> String {
    let from_x = from.x + CARD_WIDTH / 2.0;
    let to_x = to.x + CARD_WIDTH / 2.0;
    if to.y > from.y + CARD_HEIGHT {
        let from_y = from.y + CARD_HEIGHT;
        let middle = f64::midpoint(from_y, to.y);
        return format!("M{from_x},{from_y} V{middle} H{to_x} V{}", to.y);
    }
    if from.y > to.y + CARD_HEIGHT {
        let to_y = to.y + CARD_HEIGHT;
        let middle = f64::midpoint(to_y, from.y);
        return format!("M{from_x},{} V{middle} H{to_x} V{to_y}", from.y);
    }
    let is_left = from.x < to.x;
    let y = from.y + CARD_HEIGHT / 2.0;
    let start = if is_left { from.x + CARD_WIDTH } else { from.x };
    let end = if is_left { to.x } else { to.x + CARD_WIDTH };
    format!("M{start},{y} H{end}")
}
