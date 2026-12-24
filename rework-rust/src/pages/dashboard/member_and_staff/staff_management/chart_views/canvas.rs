//! The free canvas of the chart, as `OrgCanvas.svelte` draws it: the poles where
//! they were put, the frames and lines drawn around them. Only a line from a
//! pole to its parent is real data; the rest is kept apart, in
//! `/staff/org-canvas`. `org_canvas.js` moves, links and saves them.
use std::collections::HashMap;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::chart::{Schema, SchemaPole};
use crate::staff_management::{Staff, grades_and_poles::organisation::PoleLook, here};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

const CARD_WIDTH: f64 = 200.0;
const CARD_HEIGHT: f64 = 84.0;
const STAGE_WIDTH: u32 = 3000;
const STAGE_HEIGHT: u32 = 1800;
const OCHRE: &str = "#c9a227";
const USUAL_ACCENT: &str = "#6366f1";

/// `/staff/org-canvas`.
#[derive(Deserialize)]
pub struct CanvasAnswer {
    canvas: Option<Saved>,
}

#[derive(Default, Deserialize, Serialize)]
struct Saved {
    #[serde(default)]
    nodes: HashMap<String, Spot>,
    #[serde(default)]
    frames: Vec<SavedFrame>,
    #[serde(default)]
    links: Vec<SavedLink>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Spot {
    x: f64,
    y: f64,
}

#[derive(Deserialize, Serialize)]
struct SavedFrame {
    id: String,
    label: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: Option<String>,
    #[serde(default)]
    dashed: bool,
}

#[derive(Deserialize, Serialize)]
struct SavedLink {
    id: String,
    from: String,
    to: String,
    style: String,
    #[serde(default)]
    linked: bool,
}

/// As `components/staff/org_canvas.html` takes it.
#[derive(Serialize)]
pub struct Board {
    edits: bool,
    cards: Vec<BoardCard>,
    frames: Vec<Frame>,
    edges: Vec<Edge>,
    width: u32,
    height: u32,
    /// What is saved, and where each pole stands among its siblings, for
    /// `org_canvas.js`.
    saved: String,
    parents: String,
    /// Where the forms are sent.
    here: String,
}

#[derive(Serialize)]
struct BoardCard {
    id: String,
    name: String,
    /// One of Kotbo's icons or an emoji: the Svelte canvas wrote the name of an
    /// icon as text.
    look: PoleLook,
    description: String,
    members: String,
    x: f64,
    y: f64,
    accent: String,
    adds_label: String,
}

#[derive(Serialize)]
struct Frame {
    id: String,
    label: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    tint: String,
    dashed: bool,
}

#[derive(Serialize)]
struct Edge {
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

impl Board {
    pub fn of(
        staff: &Staff,
        schema: &Schema,
        answer: Option<CanvasAnswer>,
        guild_id: &str,
    ) -> Self {
        // Unread, it would be saved over: it is only shown then.
        let is_read = answer.is_some();
        let saved = answer.and_then(|answer| answer.canvas).unwrap_or_default();
        let poles = &schema.hierarchies;
        let auto = auto_spots(poles);
        let spot = |id: &str| {
            saved
                .nodes
                .get(id)
                .or_else(|| auto.get(id))
                .copied()
                .unwrap_or(Spot { x: 40.0, y: 40.0 })
        };
        let known = |id: &str| poles.iter().any(|pole| pole.id == id);
        let parents = poles.iter().filter_map(|pole| {
            let parent = pole
                .parent_hierarchy_id
                .as_deref()
                .filter(|parent| known(parent))?;
            Some(Edge {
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
        let drawn = saved
            .links
            .iter()
            .filter(|link| known(&link.from) && known(&link.to))
            .map(|link| {
                let is_dashed = link.style == "dashed";
                Edge {
                    key: link.id.clone(),
                    path: path(spot(&link.from), spot(&link.to)),
                    color: if is_dashed {
                        "var(--on-surface-variant)"
                    } else {
                        OCHRE
                    },
                    dash: if is_dashed { "6 6" } else { "" },
                    from: link.from.clone(),
                    to: link.to.clone(),
                    link: Some(link.id.clone()),
                    title: text("sm_canvas_remove_link"),
                }
            });
        let edges = parents.chain(drawn).collect();
        Self {
            edits: staff.rights.writes_grades && is_read,
            cards: poles
                .iter()
                .map(|pole| {
                    let Spot { x, y } = spot(&pole.id);
                    BoardCard {
                        id: pole.id.clone(),
                        name: pole.name.clone(),
                        look: PoleLook::of(&pole.name, pole.icon.as_deref(), pole.color.as_deref()),
                        description: pole.description.clone().unwrap_or_default(),
                        members: text_with(
                            "sm_canvas_members",
                            &[("count", &pole.member_count.to_string())],
                        ),
                        x,
                        y,
                        accent: pole
                            .color
                            .clone()
                            .filter(|color| !color.is_empty())
                            .unwrap_or_else(|| USUAL_ACCENT.to_string()),
                        adds_label: format!("{} — {}", text("sm_canvas_add_subpole"), pole.name),
                    }
                })
                .collect(),
            frames: saved
                .frames
                .iter()
                .map(|frame| Frame {
                    id: frame.id.clone(),
                    label: frame.label.clone(),
                    x: frame.x,
                    y: frame.y,
                    w: frame.w,
                    h: frame.h,
                    tint: frame
                        .color
                        .clone()
                        .unwrap_or_else(|| "var(--primary-color)".to_string()),
                    dashed: frame.dashed,
                })
                .collect(),
            edges,
            width: STAGE_WIDTH,
            height: STAGE_HEIGHT,
            saved: json!(saved).to_string(),
            parents: json!(
                poles
                    .iter()
                    .map(|pole| json!({
                        "id": pole.id,
                        "name": pole.name,
                        "parent": pole.parent_hierarchy_id,
                        "sort": pole.sort_order.unwrap_or_default(),
                    }))
                    .collect::<Vec<_>>()
            )
            .to_string(),
            here: here(guild_id),
        }
    }
}

/// Where a pole never moved stands: a row a level.
fn auto_spots(poles: &[SchemaPole]) -> HashMap<&str, Spot> {
    let depth_of = |pole: &SchemaPole| {
        let mut depth: u32 = 0;
        let mut cursor = pole.parent_hierarchy_id.as_deref();
        while let Some(at) = cursor {
            let Some(parent) = poles.iter().find(|each| each.id == at) else {
                break;
            };
            depth += 1;
            if depth >= 20 {
                break;
            }
            cursor = parent.parent_hierarchy_id.as_deref();
        }
        depth
    };
    let mut per_row: HashMap<u32, u32> = HashMap::new();
    poles
        .iter()
        .map(|pole| {
            let depth = depth_of(pole);
            let index = per_row.entry(depth).or_default();
            let spot = Spot {
                x: 40.0 + f64::from(*index) * (CARD_WIDTH + 40.0),
                y: 40.0 + f64::from(depth) * (CARD_HEIGHT + 70.0),
            };
            *index += 1;
            (pole.id.as_str(), spot)
        })
        .collect()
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
