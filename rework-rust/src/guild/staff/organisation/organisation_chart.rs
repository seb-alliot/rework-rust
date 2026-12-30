//! `/staff/org-canvas`: where the staff's chart puts its poles, the frames
//! drawn around them and the lines between them.
//!
//! Nothing the dashboard sends is stored as it comes: the drawing is rebuilt
//! field by field, within bounds.
use std::collections::BTreeMap;

use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_query::OnConflict;

use crate::enter;
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, is_truthy, length, number, text};
use entities_team::staff_org_canvas::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, network::data_server_of};

const MOST_POLES: usize = 300;
const MOST_FRAMES: usize = 60;
const MOST_LINES: usize = 400;
const LONGEST_ID: usize = 64;
const LONGEST_LABEL: usize = 60;
const LONGEST_COLOUR: usize = 9;
/// How far from the centre anything may be put, and the smallest frame.
const FARTHEST: f64 = 20_000.0;
const SMALLEST_FRAME: f64 = 40.0;

/// A whole coordinate between `least` and `FARTHEST`, 0 for what isn't a
/// number. A half rounds up, as in a browser.
fn coordinate(value: Option<&Value>, least: f64) -> i64 {
    number(value).map_or(0, |number| {
        (number + 0.5).floor().clamp(least, FARTHEST) as i64
    })
}

fn short(value: Option<&Value>, longest: usize) -> &str {
    cut_text(text(value), longest)
}

/// `#` and three to eight hexadecimal digits.
fn is_colour(colour: &str) -> bool {
    colour.strip_prefix('#').is_some_and(|digits| {
        (3..=8).contains(&digits.len()) && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

#[derive(Serialize)]
pub struct PlaceOfPole {
    pub x: i64,
    pub y: i64,
}

fn poles(sent: Option<&Value>) -> BTreeMap<&str, PlaceOfPole> {
    let Some(sent) = sent.and_then(Value::as_object) else {
        return BTreeMap::new();
    };
    sent.iter()
        .take(MOST_POLES)
        .filter(|(id, place)| length(id) <= LONGEST_ID && place.is_object())
        .map(|(id, place)| {
            let place = PlaceOfPole {
                x: coordinate(place.get("x"), -FARTHEST),
                y: coordinate(place.get("y"), -FARTHEST),
            };
            (id.as_str(), place)
        })
        .collect()
}

#[derive(Serialize)]
pub struct ShownFrame<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub color: Option<&'a str>,
    pub dashed: bool,
}

fn frames(sent: Option<&Value>) -> Vec<ShownFrame<'_>> {
    let Some(sent) = sent.and_then(Value::as_array) else {
        return Vec::new();
    };
    sent.iter()
        .take(MOST_FRAMES)
        .filter(|frame| frame.is_object())
        .filter_map(|frame| {
            let id = short(frame.get("id"), LONGEST_ID);
            if id.is_empty() {
                return None;
            }
            let colour = short(frame.get("color"), LONGEST_COLOUR);
            Some(ShownFrame {
                id,
                label: short(frame.get("label"), LONGEST_LABEL),
                x: coordinate(frame.get("x"), -FARTHEST),
                y: coordinate(frame.get("y"), -FARTHEST),
                w: coordinate(frame.get("w"), SMALLEST_FRAME),
                h: coordinate(frame.get("h"), SMALLEST_FRAME),
                color: is_colour(colour).then_some(colour),
                dashed: frame.get("dashed").is_some_and(is_truthy),
            })
        })
        .collect()
}

#[derive(Serialize)]
pub struct ShownLine<'a> {
    pub id: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub style: &'a str,
    pub linked: bool,
}

/// A full line may be `linked`: it then follows the real parent of the pole.
fn lines(sent: Option<&Value>) -> Vec<ShownLine<'_>> {
    let Some(sent) = sent.and_then(Value::as_array) else {
        return Vec::new();
    };
    sent.iter()
        .take(MOST_LINES)
        .filter(|line| line.is_object())
        .filter_map(|line| {
            let id = short(line.get("id"), LONGEST_ID);
            let from = short(line.get("from"), LONGEST_ID);
            let to = short(line.get("to"), LONGEST_ID);
            if id.is_empty() || from.is_empty() || to.is_empty() || from == to {
                return None;
            }
            let style = line
                .get("style")
                .and_then(Value::as_str)
                .filter(|style| matches!(*style, "dashed" | "ochre"))
                .unwrap_or("solid");
            let linked = style == "solid" && line.get("linked").is_some_and(is_truthy);
            Some(ShownLine {
                id,
                from,
                to,
                style,
                linked,
            })
        })
        .collect()
}

/// The drawing rebuilt from what was sent or stored.
#[derive(Serialize)]
pub struct Drawing<'a> {
    pub nodes: BTreeMap<&'a str, PlaceOfPole>,
    pub frames: Vec<ShownFrame<'a>>,
    pub links: Vec<ShownLine<'a>>,
}

fn rebuilt(drawing: &Value) -> Drawing<'_> {
    Drawing {
        nodes: poles(drawing.get("nodes")),
        frames: frames(drawing.get("frames")),
        links: lines(drawing.get("links")),
    }
}

#[derive(Serialize)]
pub struct CanvasAnswer<'a> {
    pub canvas: Drawing<'a>,
}

/// `GET /staff/org-canvas`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let stored = search!(Entity => GuildId eq data_id).first(db).await?;
    let drawing = stored.map_or(Value::Null, |stored| stored.data);
    Ok(Json(CanvasAnswer {
        canvas: rebuilt(&drawing),
    })
    .into_response())
}

/// `PUT /staff/org-canvas`: `{ canvas }`. For administrators.
pub async fn save_chart(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let drawing = rebuilt(sent.get("canvas").unwrap_or(&Value::Null));

    Entity::insert(ActiveModel {
        guild_id: Set(data_id),
        data: Set(json!(drawing)),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::column(Column::GuildId)
            .update_columns([Column::Data, Column::UpdatedAt])
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(CanvasAnswer { canvas: drawing }).into_response())
}
