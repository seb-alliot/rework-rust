//! `GET /analytics/insights/words`: the words that rise, those that fall and
//! the new ones, by their share of everything written against the share they
//! had over the days before.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    Asked, enter_paid_analysis,
    reading::periods::{Range, key},
    rounded,
};
use base::common::{database::db::read_column, web::response::Failure};
use entities_measures::guild_word_stat::{Column, Entity};
use entities_servers::guild;
use guild_core::access::InGuild;

/// The words read for a period, the most written first.
const MOST_WORDS: u64 = 3_000;
/// The words shown in each list.
const SHOWN: usize = 25;
/// Below this many uses over both periods, a word is too rare to tell.
const FEWEST_USES: i64 = 5;
/// The share against the one before, above and below which a word moves.
const RISING_FROM: f64 = 1.2;
const FALLING_UNDER: f64 = 0.8;
/// Keeps the comparison of two shares away from a division by zero.
const NEARLY_NOTHING: f64 = 1e-6;

struct Word<'a> {
    word: &'a str,
    count: i64,
    previous: i64,
    change: Option<f64>,
    /// The share against the one before.
    moved: f64,
}

impl Word<'_> {
    fn shown(&self) -> Value {
        json!({
            "word": self.word,
            "count": self.count,
            "previous": self.previous,
            "change": self.change,
        })
    }
}

/// `GET /analytics/insights/words`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let range = Range::asked(&asked);
    let guild_id = member.guild_id.as_str();

    // The words stay with their own server, even inside a network.
    let written = |start: String, end: String| {
        Entity::find()
            .select_only()
            .column(Column::Word)
            .column_as(Column::Count.sum(), "uses")
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::DateKey.gte(start))
            .filter(Column::DateKey.lte(end))
            .group_by(Column::Word)
            .order_by_desc(Column::Count.sum())
            .order_by_asc(Column::Word)
            .limit(MOST_WORDS)
            .into_tuple::<(String, Option<i64>)>()
            .all(db)
    };
    let (now, before, enabled) = tokio::try_join!(
        written(key(range.start), key(range.end)),
        written(key(range.previous_start), key(range.previous_end)),
        read_column::<guild::Entity, bool>(
            db,
            guild::Column::WordStatsEnabled,
            (guild::Column::Id, guild_id)
        ),
    )?;

    let uses = |words: &[(String, Option<i64>)]| -> HashMap<String, i64> {
        words
            .iter()
            .map(|(word, uses)| (word.clone(), uses.unwrap_or(0)))
            .collect()
    };
    let (counts, counts_before) = (uses(&now), uses(&before));
    let total = counts.values().sum::<i64>().max(1) as f64;
    let total_before = counts_before.values().sum::<i64>().max(1) as f64;

    // The words of the period first, then those only written before: lists
    // sorted on equal terms keep that order.
    let only_before = before.iter().filter(|(word, _)| !counts.contains_key(word));
    let words: Vec<Word> = now
        .iter()
        .chain(only_before)
        .filter_map(|(word, _)| {
            let count = counts.get(word).copied().unwrap_or(0);
            let previous = counts_before.get(word).copied().unwrap_or(0);
            if count.max(previous) < FEWEST_USES {
                return None;
            }
            let share = count as f64 / total;
            let share_before = previous as f64 / total_before;
            let change = (previous > 0)
                .then(|| rounded((share - share_before) / share_before * 1000.0) / 10.0);
            Some(Word {
                word,
                count,
                previous,
                change,
                moved: (share + NEARLY_NOTHING) / (share_before + NEARLY_NOTHING),
            })
        })
        .collect();

    let mut rising: Vec<&Word> = words
        .iter()
        .filter(|word| word.previous > 0 && word.moved > RISING_FROM)
        .collect();
    rising.sort_by(|a, b| b.moved.total_cmp(&a.moved));
    let mut falling: Vec<&Word> = words
        .iter()
        .filter(|word| word.count > 0 && word.moved < FALLING_UNDER)
        .collect();
    falling.sort_by(|a, b| a.moved.total_cmp(&b.moved));
    let mut fresh: Vec<&Word> = words
        .iter()
        .filter(|word| word.previous == 0 && word.count >= FEWEST_USES)
        .collect();
    fresh.sort_by_key(|word| std::cmp::Reverse(word.count));
    let shown = |words: Vec<&Word>| -> Vec<Value> {
        words.iter().take(SHOWN).map(|word| word.shown()).collect()
    };

    Ok(Json(json!({
        "range": range.shown(),
        "enabled": enabled.unwrap_or(false),
        "hasData": !now.is_empty(),
        "rising": shown(rising),
        "falling": shown(falling),
        "fresh": shown(fresh),
    }))
    .into_response())
}
