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
use base_cache::{rank_cards, shared_with_bot::kept_as};
use base_database::db::now;
use base_web::response::Failure;
use entities_progression::{
    rank_card_preference::{ActiveModel, Column, Entity, Model},
    user_achievement,
};

/// The key has a version: Redis outlives a deployment, and a card of a former
/// shape would break the drawing until it expires.
pub fn choices_key(user_id: &str) -> String {
    format!("user:{user_id}:rank_card:v2")
}

/// A card safe to draw.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card<'a> {
    background_id: &'static str,
    font_id: &'static str,
    emojis: Vec<&'a str>,
    frame_id: &'static str,
    pattern_id: &'static str,
    bar_style_id: &'static str,
    title_id: Option<&'a str>,
    badges: Vec<&'a str>,
}

/// The card of a member who picked nothing.
const USUAL_CARD: Card<'static> = Card {
    background_id: USUAL_BACKGROUND,
    font_id: USUAL_FONT,
    emojis: Vec::new(),
    frame_id: USUAL_FRAME,
    pattern_id: USUAL_PATTERN,
    bar_style_id: USUAL_BAR_STYLE,
    title_id: None,
    badges: Vec::new(),
};

/// The texts of `list` that `is_kept` accepts, each once, `most` at the most.
fn accepted_choices(
    list: Option<&Value>,
    most: usize,
    is_kept: impl Fn(&str) -> bool,
) -> Vec<&str> {
    let mut kept: Vec<&str> = Vec::new();
    for one in list.and_then(Value::as_array).into_iter().flatten() {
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
fn safe_card<'a>(raw: &'a Map<String, Value>, earned: &HashSet<String>) -> Card<'a> {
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

    Card {
        background_id: background.map_or(USUAL_BACKGROUND, |preset| preset.id),
        font_id: font.map_or(USUAL_FONT, |font| font.id),
        emojis: accepted_choices(raw.get("emojis"), MAX_EMOJIS, is_emoji),
        frame_id: decor(FRAMES, "frameId", USUAL_FRAME),
        pattern_id: decor(PATTERNS, "patternId", USUAL_PATTERN),
        bar_style_id: decor(BAR_STYLES, "barStyleId", USUAL_BAR_STYLE),
        title_id: named("titleId").filter(|id| is_held(id)),
        badges: accepted_choices(raw.get("badges"), MAX_BADGES, is_held),
    }
}

/// The line of a member, as the dashboard sends a card.
fn stored(line: Model) -> Map<String, Value> {
    let fields: [(&str, Value); 8] = [
        ("backgroundId", line.background_id.into()),
        ("fontId", line.font_id.into()),
        ("emojis", line.emojis),
        ("frameId", line.frame_id.into()),
        ("patternId", line.pattern_id.into()),
        ("barStyleId", line.bar_style_id.into()),
        ("titleId", line.title_id.into()),
        ("badges", line.badges),
    ];
    fields
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

/// What may be drawn on the member's card: the achievements written down, or
/// the whole catalogue for the Kotbo team, apart from what is given by hand.
async fn drawable(engine: &AEngine, user_id: &str) -> Result<HashSet<String>, DbErr> {
    let key = drawable_key(user_id);
    if let Some(kept) = kept_as(engine, &key).await {
        return Ok(kept);
    }
    let db = &engine.db;
    let written: Vec<String> = search!(user_achievement::Entity => UserId eq user_id)
        .into_select()
        .select_only()
        .column(user_achievement::Column::AchievementId)
        .into_tuple()
        .all(db)
        .await?;
    let mut ids: Vec<String> = Vec::new();
    if is_bot_admin(db, user_id).await? {
        let open_to_team = ACHIEVEMENTS.iter().filter(|one| one.metric != MANUAL);
        ids.extend(open_to_team.map(|one| one.id.to_string()));
    }
    let mut drawable: HashSet<String> = ids.iter().cloned().collect();
    ids.extend(written.into_iter().filter(|id| drawable.insert(id.clone())));
    rank_cards::keep(engine, &key, &ids).await;
    Ok(drawable)
}

async fn line_of(db: &ADb, user_id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => UserId eq user_id.to_string())
        .first(db)
        .await
}

/// The member's card. What is kept for some is checked again at each read: a
/// member who left the Kotbo team doesn't keep their crown.
pub async fn read(engine: &AEngine, user_id: &str) -> Result<Value, Failure> {
    let key = choices_key(user_id);
    if let Some(kept) = rank_cards::read(engine, &key).await {
        return Ok(kept);
    }
    let stored = line_of(&engine.db, user_id).await?.map(stored);
    let card = match &stored {
        Some(stored) => safe_card(stored, &drawable(engine, user_id).await?),
        None => USUAL_CARD,
    };
    rank_cards::keep(engine, &key, &card).await;
    Ok(json!(card))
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
    let card = safe_card(&asked, earned);

    Entity::insert(ActiveModel {
        user_id: Set(user_id.to_string()),
        background_id: Set(card.background_id.to_string()),
        font_id: Set(card.font_id.to_string()),
        emojis: Set(json!(card.emojis)),
        frame_id: Set(card.frame_id.to_string()),
        pattern_id: Set(card.pattern_id.to_string()),
        bar_style_id: Set(card.bar_style_id.to_string()),
        title_id: Set(card.title_id.map(String::from)),
        badges: Set(json!(card.badges)),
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
    Ok(json!(card))
}
