//! The free canvas of the chart, as `OrgCanvas.svelte` draws it: the poles where
//! they were put, the frames and lines drawn around them. Only a line from a
//! pole to its parent is real data; the rest is kept apart, in
//! `/staff/org-canvas`. `org_canvas.js` moves, links and saves them.
use std::collections::{BTreeMap, HashMap};

use runique::prelude::*;

use super::{
    canvas_lines::{Edge, edges},
    chart::{Schema, SchemaPole},
};
use crate::staff_management::{Staff, as_json, grades_and_poles::organisation::PoleLook, here};
use base_writing::sent_values::Filled;
use tools::writing::translated_texts::{text, text_with};

pub(super) const CARD_WIDTH: f64 = 200.0;
pub(super) const CARD_HEIGHT: f64 = 84.0;
const STAGE_WIDTH: u32 = 3000;
const STAGE_HEIGHT: u32 = 1800;
const USUAL_ACCENT: &str = "#6366f1";

/// `/staff/org-canvas`.
#[derive(Deserialize)]
pub struct CanvasAnswer {
    canvas: Option<Saved>,
}

#[derive(Default, Deserialize, Serialize)]
struct Saved {
    #[serde(default)]
    nodes: BTreeMap<String, Spot>,
    #[serde(default)]
    frames: Vec<SavedFrame>,
    #[serde(default)]
    links: Vec<SavedLink>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct Spot {
    pub(super) x: f64,
    pub(super) y: f64,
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
pub(super) struct SavedLink {
    pub(super) id: String,
    pub(super) from: String,
    pub(super) to: String,
    pub(super) style: String,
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
        let siblings: Vec<_> = poles.iter().map(Sibling::of).collect();
        Self {
            edits: staff.rights.writes_grades && is_read,
            cards: poles
                .iter()
                .map(|pole| BoardCard::of(pole, spot(&pole.id)))
                .collect(),
            edges: edges(poles, &saved.links, spot),
            saved: as_json(&saved),
            parents: as_json(&siblings),
            frames: saved.frames.into_iter().map(Frame::of).collect(),
            width: STAGE_WIDTH,
            height: STAGE_HEIGHT,
            here: here(guild_id),
        }
    }
}

impl BoardCard {
    fn of(pole: &SchemaPole, Spot { x, y }: Spot) -> Self {
        let count = pole.member_count.to_string();
        let color = pole.color.filled();
        Self {
            id: pole.id.clone(),
            name: pole.name.clone(),
            look: PoleLook::of(&pole.name, pole.icon.as_deref(), pole.color.as_deref()),
            description: pole.description.clone().unwrap_or_default(),
            members: text_with("sm_canvas_members", &[("count", &count)]),
            x,
            y,
            accent: color.unwrap_or(USUAL_ACCENT).to_string(),
            adds_label: format!("{} — {}", text("sm_canvas_add_subpole"), pole.name),
        }
    }
}

impl Frame {
    fn of(frame: SavedFrame) -> Self {
        let tint = frame.color;
        Self {
            id: frame.id,
            label: frame.label,
            x: frame.x,
            y: frame.y,
            w: frame.w,
            h: frame.h,
            tint: tint.unwrap_or_else(|| "var(--primary-color)".to_string()),
            dashed: frame.dashed,
        }
    }
}

/// Where a pole stands among its siblings.
#[derive(Serialize)]
struct Sibling<'a> {
    id: &'a str,
    name: &'a str,
    parent: Option<&'a str>,
    sort: i64,
}

impl<'a> Sibling<'a> {
    fn of(pole: &'a SchemaPole) -> Self {
        Self {
            id: &pole.id,
            name: &pole.name,
            parent: pole.parent_hierarchy_id.as_deref(),
            sort: pole.sort_order.unwrap_or_default(),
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
