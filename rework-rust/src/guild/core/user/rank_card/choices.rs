//! What a member picked for their card. Anything the catalogue doesn't know,
//! or that the member didn't earn, gives way to the usual choice: a usual card
//! is better than a `/rank` that fails.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::OnConflict;

use super::{
    achievements::drawable_key,
    catalogue::{
        ACHIEVEMENTS, BACKGROUNDS, BAR_STYLES, Decor, EMOJIS, FONTS, FRAMES, MANUAL, MAX_BADGES,
        MAX_EMOJIS, PATTERNS, USUAL_BACKGROUND, USUAL_BAR_STYLE, USUAL_FONT, USUAL_FRAME,
        USUAL_PATTERN,
    },
};
use crate::user::access::is_bot_admin;
use base::{
    cache::rank_cards,
    common::{database::db::now, web::response::Failure},
};
use entities_progression::{
    rank_card_preference::{ActiveModel, Column, Entity, Model},
    user_achievement,
};

/// The key has a version: Redis outlives a deployment, and a card of a former
/// shape would break the drawing until it expires.
pub fn choices_key(user_id: &str) -> String {
    format!("user:{user_id}:rank_card:v2")
}

/// The card of a member who picked nothing.
fn usual_card() -> Value {
    json!({
        "backgroundId": USUAL_BACKGROUND,
        "fontId": USUAL_FONT,
        "emojis": [],
        "frameId": USUAL_FRAME,
        "patternId": USUAL_PATTERN,
        "barStyleId": USUAL_BAR_STYLE,
        "titleId": null,
        "badges": [],
    })
}

/// The texts of `list` that `is_kept` accepts, each once, `most` at the most.
fn accepted_choices(list: &Value, most: usize, is_kept: impl Fn(&str) -> bool) -> Vec<&str> {
    let mut kept: Vec<&str> = Vec::new();
    for one in list.as_array().into_iter().flatten() {
        let Some(one) = one.as_str() else {
            continue;
        };
        if kept.len() < most && is_kept(one) && !kept.contains(&one) {
            kept.push(one);
        }
    }
    kept
}

/// `raw` brought back to a card safe to draw, for a member who holds `earned`.
fn safe_card(raw: &Value, earned: &HashSet<String>) -> Value {
    let named = |field: &str| raw.get(field).and_then(Value::as_str);
    let is_open = |unlocked_by: Option<&str>| unlocked_by.is_none_or(|id| earned.contains(id));
    let is_held = |id: &str| ACHIEVEMENTS.iter().any(|one| one.id == id) && earned.contains(id);
    let decor = |presets: &'static [Decor], field: &str, usual: &'static str| {
        let preset = presets
            .iter()
            .find(|preset| Some(preset.id) == named(field) && is_open(preset.unlocked_by));
        preset.map_or(usual, |preset| preset.id)
    };
    let background = BACKGROUNDS
        .iter()
        .find(|preset| Some(preset.id) == named("backgroundId") && is_open(preset.unlocked_by));
    let font = FONTS.iter().find(|font| Some(font.id) == named("fontId"));
    let is_emoji = |emoji: &str| EMOJIS.iter().any(|(value, _)| *value == emoji);

    json!({
        "backgroundId": background.map_or(USUAL_BACKGROUND, |preset| preset.id),
        "fontId": font.map_or(USUAL_FONT, |font| font.id),
        "emojis": accepted_choices(&raw["emojis"], MAX_EMOJIS, is_emoji),
        "frameId": decor(FRAMES, "frameId", USUAL_FRAME),
        "patternId": decor(PATTERNS, "patternId", USUAL_PATTERN),
        "barStyleId": decor(BAR_STYLES, "barStyleId", USUAL_BAR_STYLE),
        "titleId": named("titleId").filter(|id| is_held(id)),
        "badges": accepted_choices(&raw["badges"], MAX_BADGES, is_held),
    })
}

/// The line of a member, as the dashboard sends a card.
fn stored(line: Model) -> Map<String, Value> {
    let card = json!({
        "backgroundId": line.background_id,
        "fontId": line.font_id,
        "emojis": line.emojis,
        "frameId": line.frame_id,
        "patternId": line.pattern_id,
        "barStyleId": line.bar_style_id,
        "titleId": line.title_id,
        "badges": line.badges,
    });
    match card {
        Value::Object(card) => card,
        _ => Map::new(),
    }
}

/// What may be drawn on the member's card: the achievements written down, or
/// the whole catalogue for the Kotbo team, apart from what is given by hand.
async fn drawable(engine: &AEngine, user_id: &str) -> Result<HashSet<String>, DbErr> {
    let key = drawable_key(user_id);
    if let Some(kept) = rank_cards::read(engine, &key).await {
        let ids = kept.as_array().into_iter().flatten();
        return Ok(ids.filter_map(Value::as_str).map(String::from).collect());
    }
    let db = &engine.db;
    let written: Vec<String> = user_achievement::Entity::find()
        .select_only()
        .column(user_achievement::Column::AchievementId)
        .filter(user_achievement::Column::UserId.eq(user_id))
        .into_tuple()
        .all(db)
        .await?;
    let mut ids: Vec<String> = Vec::new();
    if is_bot_admin(db, user_id).await? {
        let open_to_team = ACHIEVEMENTS.iter().filter(|one| one.metric != MANUAL);
        ids.extend(open_to_team.map(|one| one.id.to_string()));
    }
    for id in written {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    rank_cards::keep(engine, &key, &json!(ids)).await;
    Ok(ids.into_iter().collect())
}

async fn line_of(db: &ADb, user_id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(user_id.to_string()).one(db).await
}

/// The member's card. What is kept for some is checked again at each read: a
/// member who left the Kotbo team doesn't keep their crown.
pub async fn read(engine: &AEngine, user_id: &str) -> Result<Value, Failure> {
    let key = choices_key(user_id);
    if let Some(kept) = rank_cards::read(engine, &key).await {
        return Ok(kept);
    }
    let card = match line_of(&engine.db, user_id).await? {
        Some(line) => safe_card(
            &Value::Object(stored(line)),
            &drawable(engine, user_id).await?,
        ),
        None => usual_card(),
    };
    rank_cards::keep(engine, &key, &card).await;
    Ok(card)
}

/// Saves what `sent` changes of the card, for a member who holds `earned`. A
/// field that isn't sent keeps its value: a tab opened before an update would
/// otherwise erase the settings it doesn't know. `null` is a value sent, and
/// does take the title away.
pub async fn save(
    engine: &AEngine,
    user_id: &str,
    sent: &Value,
    earned: &HashSet<String>,
) -> Result<Value, Failure> {
    let db = &engine.db;
    let mut asked = line_of(db, user_id).await?.map(stored).unwrap_or_default();
    if let Some(sent) = sent.as_object() {
        asked.extend(sent.clone());
    }
    let card = safe_card(&Value::Object(asked), earned);
    let named = |field: &str| card[field].as_str().unwrap_or_default().to_string();

    Entity::insert(ActiveModel {
        user_id: Set(user_id.to_string()),
        background_id: Set(named("backgroundId")),
        font_id: Set(named("fontId")),
        emojis: Set(card["emojis"].clone()),
        frame_id: Set(named("frameId")),
        pattern_id: Set(named("patternId")),
        bar_style_id: Set(named("barStyleId")),
        title_id: Set(card["titleId"].as_str().map(String::from)),
        badges: Set(card["badges"].clone()),
        updated_at: Set(now()),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::column(Column::UserId)
            .update_columns([
                Column::BackgroundId,
                Column::FontId,
                Column::Emojis,
                Column::FrameId,
                Column::PatternId,
                Column::BarStyleId,
                Column::TitleId,
                Column::Badges,
                Column::UpdatedAt,
            ])
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    rank_cards::keep(engine, &choices_key(user_id), &card).await;
    Ok(card)
}
