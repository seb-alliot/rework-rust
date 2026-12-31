//! `GET /analytics/insights/words`: the words that rise, those that fall and
//! the new ones, by their share of everything written against the share they
//! had over the days before.
use runique::prelude::*;

use crate::{
    Asked, enter_paid_analysis,
    reading::periods::{Range, ShownRange, key},
};
use base_database::db::read_column;
use base_web::response::Failure;
use base_writing::format::rounded;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownWords<'a> {
    pub range: ShownRange,
    pub enabled: bool,
    pub has_data: bool,
    #[serde(flatten)]
    pub lists: MovingWords<'a>,
}

#[derive(Serialize)]
pub struct MovingWords<'a> {
    pub rising: Vec<Word<'a>>,
    pub falling: Vec<Word<'a>>,
    pub fresh: Vec<Word<'a>>,
}

#[derive(Clone, Copy, Serialize)]
pub struct Word<'a> {
    pub word: &'a str,
    pub count: i64,
    pub previous: i64,
    pub change: Option<f64>,
    /// The share against the one before.
    #[serde(skip)]
    moved: f64,
}

/// A word and how many times it was written.
type Uses = (String, Option<i64>);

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
            .into_tuple::<Uses>()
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

    let lists = MovingWords::of(&now, &before);
    Ok(Json(ShownWords {
        range: range.shown(),
        enabled: enabled.unwrap_or(false),
        has_data: !now.is_empty(),
        lists,
    })
    .into_response())
}

fn by_word(uses: &[Uses]) -> HashMap<&str, i64> {
    uses.iter()
        .map(|(word, uses)| (word.as_str(), uses.unwrap_or(0)))
        .collect()
}

impl<'a> MovingWords<'a> {
    /// The words written `now` against those written `before`.
    fn of(now: &'a [Uses], before: &'a [Uses]) -> Self {
        let (counts, counts_before) = (by_word(now), by_word(before));
        let total = counts.values().sum::<i64>().max(1) as f64;
        let total_before = counts_before.values().sum::<i64>().max(1) as f64;

        // The words of the period first, then those only written before: lists
        // sorted on equal terms keep that order.
        let only_before = before
            .iter()
            .filter(|(word, _)| !counts.contains_key(word.as_str()));
        let words: Vec<Word> = now
            .iter()
            .chain(only_before)
            .filter_map(|(word, _)| {
                let count = counts.get(word.as_str()).copied().unwrap_or(0);
                let previous = counts_before.get(word.as_str()).copied().unwrap_or(0);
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

        let mut rising: Vec<Word> = words
            .iter()
            .copied()
            .filter(|word| word.previous > 0 && word.moved > RISING_FROM)
            .collect();
        rising.sort_by(|a, b| b.moved.total_cmp(&a.moved));
        let mut falling: Vec<Word> = words
            .iter()
            .copied()
            .filter(|word| word.count > 0 && word.moved < FALLING_UNDER)
            .collect();
        falling.sort_by(|a, b| a.moved.total_cmp(&b.moved));
        let mut fresh: Vec<Word> = words
            .iter()
            .copied()
            .filter(|word| word.previous == 0 && word.count >= FEWEST_USES)
            .collect();
        fresh.sort_by_key(|word| std::cmp::Reverse(word.count));

        for words in [&mut rising, &mut falling, &mut fresh] {
            words.truncate(SHOWN);
        }
        Self {
            rising,
            falling,
            fresh,
        }
    }
}
