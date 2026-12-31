//! What is asked of AegisAI. Each text goes with `save`: it only joins what AegisAI learns
//! from when the server agreed to it.
// Bot: aegisClient.ts.
mod health;

use std::{fmt, time::Instant};

use reqwest::{Client, StatusCode};
use runique::prelude::{
    Deserialize, Duration, LazyLock, Regex, Serialize,
    serde_json::{Value, json},
};

pub use self::health::{Window, is_available, is_healthy, retry_in, status, take_window};
use base_settings::text as setting;
use base_writing::sent_values::leading_number;

const USUAL_ADDRESS: &str = "https://aegisai.kotbo.fr";
const USUAL_PATIENCE: u64 = 5000;

static TOPIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[a-z_]{1,40}$").expect("the pattern is valid"));

struct Aegis {
    http: Client,
    address: String,
    key: String,
}

/// `None` without its key.
static AEGIS: LazyLock<Option<Aegis>> = LazyLock::new(|| {
    let key = setting("AEGISAI_API_KEY")?;
    let address = setting("AEGISAI_URL").unwrap_or_else(|| USUAL_ADDRESS.to_string());
    let patience = positive("AEGISAI_TIMEOUT_MS", USUAL_PATIENCE);
    Some(Aegis {
        http: Client::builder()
            .user_agent("Kotbo")
            .timeout(Duration::from_millis(patience))
            .build()
            .expect("the HTTP client can be built"),
        address: address.trim_end_matches('/').to_string(),
        key,
    })
});

/// A variable that holds a number above zero, else the usual one.
pub fn positive(name: &str, usual: u64) -> u64 {
    let set = setting(name).and_then(|text| leading_number(&text));
    let set = set.and_then(|number| u64::try_from(number).ok());
    set.filter(|number| *number > 0).unwrap_or(usual)
}

pub fn is_set() -> bool {
    AEGIS.is_some()
}

/// Which models read a text.
#[derive(Clone, Copy)]
pub struct Models {
    pub toxicity: bool,
    pub emotion: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Emotion {
    Joy,
    Sad,
    Anger,
    Fear,
    Surprise,
    Neutral,
}

impl Emotion {
    pub fn name(self) -> &'static str {
        match self {
            Self::Joy => "joy",
            Self::Sad => "sad",
            Self::Anger => "anger",
            Self::Fear => "fear",
            Self::Surprise => "surprise",
            Self::Neutral => "neutral",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Felt {
    pub label: Emotion,
    /// From 0 to 1, as the toxicity.
    pub score: f64,
}

/// What the models found; `None` for the one that wasn't asked.
#[derive(Clone, Copy, Debug, Default)]
pub struct Notes {
    pub toxicity: Option<f64>,
    pub emotion: Option<Felt>,
}

/// Why there is no score.
#[derive(Debug)]
pub enum Unscored {
    NotSet,
    /// Too many failures in a row: AegisAI isn't asked for a while.
    LeftAlone,
    Failed(String),
}

impl fmt::Display for Unscored {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSet => f.write_str("AEGISAI_API_KEY absente"),
            Self::LeftAlone => f.write_str("AegisAI suspendu après une série d'échecs"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

/// Scores `text` with the models wanted, one at least.
pub async fn score(text: &str, saves: bool, models: Models) -> Result<Notes, Unscored> {
    let sent = json!({ "text": text, "save": saves });
    match (models.toxicity, models.emotion) {
        (true, true) => {
            let read = |answer: &Value| {
                Some(Notes {
                    toxicity: Some(toxicity_in(&answer["toxic"])?),
                    emotion: Some(emotion_in(&answer["emotion"])?),
                })
            };
            ask("scan", &sent, read).await
        }
        (true, false) => {
            let toxicity = Some(ask("analyze", &sent, toxicity_in).await?);
            Ok(Notes {
                toxicity,
                emotion: None,
            })
        }
        _ => {
            let emotion = ask("emotion", &json!({ "text": text }), emotion_in).await?;
            Ok(Notes {
                toxicity: None,
                emotion: Some(emotion),
            })
        }
    }
}

/// What `text` is about, three topics at most. Nothing depends on it: its failures don't
/// count against the scores.
pub async fn topics_of(text: &str) -> Result<Vec<String>, Unscored> {
    let sent = json!({ "text": text });
    let answer = send("topic", &sent).await.map_err(|why| why.on("topic"))?;
    let topics = answer["topics"].as_array().and_then(|topics| {
        let label = |topic: &Value| {
            let label = topic["label"].as_str()?;
            (label != "_all" && TOPIC.is_match(label)).then(|| label.to_string())
        };
        topics.iter().map(label).collect::<Option<Vec<_>>>()
    });
    topics.ok_or_else(|| unexpected("topic"))
}

fn is_score(score: &f64) -> bool {
    (0.0..=1.0).contains(score)
}

fn toxicity_in(answer: &Value) -> Option<f64> {
    answer["toxicity"].as_f64().filter(is_score)
}

/// An emotion not known is refused rather than guessed.
fn emotion_in(answer: &Value) -> Option<Felt> {
    let felt = Felt::deserialize(answer).ok()?;
    is_score(&felt.score).then_some(felt)
}

/// Its text isn't repeated: it may hold the message.
fn unexpected(route: &str) -> Unscored {
    Unscored::Failed(format!("/{route} : réponse inattendue"))
}

/// Asks for a score, and notes how AegisAI is doing.
async fn ask<T>(
    route: &str,
    sent: &Value,
    read: impl Fn(&Value) -> Option<T>,
) -> Result<T, Unscored> {
    let asked_at = Instant::now();
    match send(route, sent).await {
        Ok(answer) => {
            let found = read(&answer);
            health::answered(asked_at.elapsed(), found.is_some());
            found.ok_or_else(|| unexpected(route))
        }
        Err(why) => {
            match why {
                NotSent::NotSet | NotSent::LeftAlone => {}
                NotSent::Refused(status) => health::refused(asked_at.elapsed(), status),
                NotSent::Unreachable { is_late } => health::unreachable(is_late),
            }
            Err(why.on(route))
        }
    }
}

/// Why there is no answer.
#[derive(Clone, Copy)]
enum NotSent {
    NotSet,
    LeftAlone,
    Refused(StatusCode),
    Unreachable { is_late: bool },
}

impl NotSent {
    fn on(self, route: &str) -> Unscored {
        let why = match self {
            Self::NotSet => return Unscored::NotSet,
            Self::LeftAlone => return Unscored::LeftAlone,
            Self::Refused(status) => format!("a répondu {}", status.as_u16()),
            Self::Unreachable { is_late: true } => "pas de réponse à temps".to_string(),
            Self::Unreachable { is_late: false } => "injoignable".to_string(),
        };
        Unscored::Failed(format!("/{route} : {why}"))
    }
}

/// An answer that isn't JSON is given as nothing.
async fn send(route: &str, sent: &Value) -> Result<Value, NotSent> {
    let aegis = AEGIS.as_ref().ok_or(NotSent::NotSet)?;
    if !is_available() {
        return Err(NotSent::LeftAlone);
    }
    health::count_request();
    let unreachable = |error: reqwest::Error| NotSent::Unreachable {
        is_late: error.is_timeout(),
    };
    let answer = aegis
        .http
        .post(format!("{}/{route}", aegis.address))
        .header("Authorization", format!("Aegis {}", aegis.key))
        .json(sent)
        .send()
        .await
        .map_err(unreachable)?;
    if !answer.status().is_success() {
        return Err(NotSent::Refused(answer.status()));
    }
    match answer.json().await {
        Ok(answer) => Ok(answer),
        Err(error) if error.is_timeout() => Err(unreachable(error)),
        Err(_) => Ok(Value::Null),
    }
}
