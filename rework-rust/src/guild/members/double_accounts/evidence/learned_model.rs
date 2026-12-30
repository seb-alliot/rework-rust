//! How likely a detection is to be right, learned from what the staff decided of the
//! earlier ones: a logistic regression, whose answer is mixed with the score of the
//! signals.
//!
//! The model of a server starts from the one of every server and moves away from it as
//! its own staff decides.
// Bot: dc/learning.ts, `assessWithLearnedModel`; dc/logisticModel.ts.
use std::time::{Duration, Instant};

use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
};

use super::signals::{FAMILY_COUNT, KINDS, Signal};
use entities_protection::dc_detection_sample::{Column, Entity};

const RIGHT: &str = "TRUE_POSITIVE";
const WRONG: &str = "FALSE_POSITIVE";
/// The decisions a model needs, and the latest ones it reads.
const FEWEST_OF_SERVER: usize = 10;
const FEWEST_OF_ALL: usize = 20;
const MOST_OF_SERVER: u64 = 2000;
const MOST_OF_ALL: u64 = 5000;
const KEPT_FOR: Duration = Duration::from_secs(30 * 60);

/// One per kind of signal, then the number of families.
const SIZE: usize = KINDS.len() + 1;
type Features = [f64; SIZE];

/// The models trained lately, by server; that of every server under `None`. Held while
/// one is trained: two requests don't train the same.
static MODELS: LazyLock<tokio::sync::Mutex<HashMap<Option<String>, Kept>>> =
    LazyLock::new(tokio::sync::Mutex::default);

struct Kept {
    model: Option<Arc<Model>>,
    trained_at: Instant,
}

struct Model {
    coefficients: Features,
    bias: f64,
    /// How many decisions it was trained on.
    decisions: usize,
}

/// What was learned that applies to a server.
pub(super) struct Learned {
    of_server: Option<Arc<Model>>,
    of_all: Option<Arc<Model>>,
}

/// What was learned says of a detection.
pub struct Opinion {
    /// How likely it is to be right, from 0 to 1.
    pub likely: f64,
    /// What this counts for in the score, from 0 to 1.
    pub share: f64,
    /// The decisions it was learned from: on the server, and on them all.
    pub here: usize,
    pub everywhere: usize,
}

impl Opinion {
    /// `score` mixed with it.
    pub fn mixed_with(&self, score: i64) -> i64 {
        let mixed = (1.0 - self.share) * score as f64 + self.share * 100.0 * self.likely;
        mixed.round().clamp(0.0, 100.0) as i64
    }
}

/// The staff of the server decided: its model, and that of every server, are out of date.
pub(in crate::double_accounts) async fn forget(data_id: &str) {
    let mut models = MODELS.lock().await;
    models.remove(&None);
    models.remove(&Some(data_id.to_string()));
}

impl Learned {
    pub async fn of(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let mut models = MODELS.lock().await;
        models.retain(|_, kept| kept.trained_at.elapsed() < KEPT_FOR);
        let of_all = match models.get(&None) {
            Some(kept) => kept.model.clone(),
            None => {
                let model = trained(db, None, None).await?;
                models.insert(None, Kept::now(model.clone()));
                model
            }
        };
        let server = Some(data_id.to_string());
        let of_server = match models.get(&server) {
            Some(kept) => kept.model.clone(),
            None => {
                let model = trained(db, Some(data_id), of_all.clone()).await?;
                models.insert(server, Kept::now(model.clone()));
                model
            }
        };
        Ok(Self { of_server, of_all })
    }

    /// `score` mixed with what was learned, the more so as there were more decisions.
    pub fn mixed(&self, score: i64, signals: &[Signal], families: usize) -> i64 {
        let opinion = self.opinion(signals, families);
        opinion.map_or(score, |opinion| opinion.mixed_with(score))
    }

    /// `None` while too few decisions were made.
    pub fn opinion(&self, signals: &[Signal], families: usize) -> Option<Opinion> {
        /// The most the model may count for.
        const LARGEST_SHARE: f64 = 0.6;
        /// The decisions that give it half of that.
        const HALF_SURE: f64 = 40.0;
        /// What a decision made on another server counts for.
        const ELSEWHERE: f64 = 0.25;

        let model = self.of_server.as_ref().or(self.of_all.as_ref())?;
        let decisions = |model: &Option<Arc<Model>>| model.as_ref().map_or(0, |m| m.decisions);
        let (here, everywhere) = (decisions(&self.of_server), decisions(&self.of_all));
        let decided = here as f64 + ELSEWHERE * everywhere as f64;
        let share = LARGEST_SHARE * decided / (decided + HALF_SURE);

        let strongest = |kind: &str| {
            let of_kind = signals.iter().filter(|signal| signal.kind == kind);
            of_kind.map(|signal| signal.score).max().unwrap_or(0) as f64
        };
        Some(Opinion {
            likely: model.probability(&features(strongest, families as f64)),
            share,
            here,
            everywhere,
        })
    }
}

impl Kept {
    fn now(model: Option<Arc<Model>>) -> Self {
        Self {
            model,
            trained_at: Instant::now(),
        }
    }
}

impl Model {
    fn probability(&self, features: &Features) -> f64 {
        sigmoid(self.bias + product(&self.coefficients, features))
    }
}

fn features(score_of: impl Fn(&str) -> f64, families: f64) -> Features {
    let mut features = [0.0; SIZE];
    for (feature, (kind, _)) in features.iter_mut().zip(KINDS) {
        *feature = (score_of(kind) / 100.0).clamp(0.0, 1.0);
    }
    features[SIZE - 1] = (families / FAMILY_COUNT).clamp(0.0, 1.0);
    features
}

fn product(first: &Features, second: &Features) -> f64 {
    first.iter().zip(second).map(|(a, b)| a * b).sum()
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// The model of `server`, or of every server: `None` while there are too few decisions.
async fn trained(
    db: &ADb,
    server: Option<&str>,
    prior: Option<Arc<Model>>,
) -> Result<Option<Arc<Model>>, DbErr> {
    let (fewest, most) = match server {
        Some(_) => (FEWEST_OF_SERVER, MOST_OF_SERVER),
        None => (FEWEST_OF_ALL, MOST_OF_ALL),
    };
    let mut decided = Entity::find().filter(Column::Label.is_in([RIGHT, WRONG]));
    if let Some(server) = server {
        decided = decided.filter(Column::GuildId.eq(server));
    }
    let decided: Vec<(Option<String>, Value)> = decided
        .order_by_desc(Column::CreatedAt)
        .limit(most)
        .select_only()
        .columns([Column::Label, Column::Features])
        .into_tuple()
        .all(db)
        .await?;
    if decided.len() < fewest {
        return Ok(None);
    }
    // Hundreds of passes over thousands of decisions: not on the threads that answer.
    let training = tokio::task::spawn_blocking(move || {
        let samples: Vec<(Features, bool)> = decided
            .iter()
            .map(|(label, kept)| {
                let score_of = |kind: &str| kept["signals"][kind].as_f64().unwrap_or(0.0);
                let families = kept["distinctFamilies"].as_f64().unwrap_or(0.0);
                let is_right = label.as_deref() == Some(RIGHT);
                (features(score_of, families), is_right)
            })
            .collect();
        train(&samples, prior.as_deref())
    });
    let model = training
        .await
        .map_err(|error| DbErr::Custom(error.to_string()))?;
    Ok(model.map(Arc::new))
}

/// A full gradient descent, pulled towards `prior`. Both classes weigh the same: the
/// staff confirms far more than it dismisses, or the other way round, and the model would
/// only learn that. `None` without both of them.
fn train(samples: &[(Features, bool)], prior: Option<&Model>) -> Option<Model> {
    const PASSES: usize = 400;
    const PULL: f64 = 0.3;
    const STILL: f64 = 1e-10;

    let right = samples.iter().filter(|(_, is_right)| *is_right).count();
    let wrong = samples.len() - right;
    if right == 0 || wrong == 0 {
        return None;
    }
    let anchor = prior.map_or([0.0; SIZE], |prior| prior.coefficients);
    let mut model = Model {
        coefficients: anchor,
        bias: prior.map_or(0.0, |prior| prior.bias),
        decisions: samples.len(),
    };
    let count = samples.len() as f64;
    let pull = PULL / count;
    let weight_of_right = count / (2.0 * right as f64);
    let weight_of_wrong = count / (2.0 * wrong as f64);

    for _ in 0..PASSES {
        let mut slope = [0.0; SIZE];
        let mut slope_of_bias = 0.0;
        for (features, is_right) in samples {
            let likely = model.probability(features);
            let error = if *is_right {
                (likely - 1.0) * weight_of_right
            } else {
                likely * weight_of_wrong
            };
            for (slope, feature) in slope.iter_mut().zip(features) {
                *slope += error * feature;
            }
            slope_of_bias += error;
        }
        let mut size = slope_of_bias * slope_of_bias;
        for (slope, (coefficient, anchor)) in slope
            .iter_mut()
            .zip(model.coefficients.iter_mut().zip(anchor))
        {
            *slope = *slope / count + pull * (*coefficient - anchor);
            size += *slope * *slope;
            *coefficient -= *slope;
        }
        model.bias -= slope_of_bias / count;
        if size < STILL {
            break;
        }
    }
    Some(model)
}
