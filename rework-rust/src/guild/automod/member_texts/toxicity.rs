//! How toxic AegisAI finds a text.
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use reqwest::Client;
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use base_settings::text as setting;
use base_writing::sent_values::cut_text;
use entities_protection::aegis_config as config;

const USUAL_ADDRESS: &str = "https://aegisai.kotbo.fr";
/// A member waits for their comment meanwhile.
const PATIENCE: Duration = Duration::from_secs(3);
const LONGEST_TEXT: usize = 2000;
/// After as many failures in a row, AegisAI is left alone for a while.
const FAILURES: u32 = 5;
const LEFT_ALONE: Duration = Duration::from_secs(30);

struct Aegis {
    http: Client,
    address: String,
    key: String,
}

/// `None` without its key.
static AEGIS: LazyLock<Option<Aegis>> = LazyLock::new(|| {
    let address = setting("AEGISAI_URL").unwrap_or_else(|| USUAL_ADDRESS.to_string());
    Some(Aegis {
        http: Client::builder()
            .user_agent("Kotbo")
            .timeout(PATIENCE)
            .build()
            .expect("the HTTP client can be built"),
        address: address.trim_end_matches('/').to_string(),
        key: setting("AEGISAI_API_KEY")?,
    })
});

#[derive(Default)]
struct Failures {
    in_a_row: u32,
    until: Option<Instant>,
}

static FAILED: LazyLock<Mutex<Failures>> = LazyLock::new(Mutex::default);

fn is_left_alone() -> bool {
    let failed = FAILED.lock().unwrap_or_else(PoisonError::into_inner);
    failed.until.is_some_and(|until| Instant::now() < until)
}

fn count(succeeded: bool) {
    let mut failed = FAILED.lock().unwrap_or_else(PoisonError::into_inner);
    failed.in_a_row = if succeeded { 0 } else { failed.in_a_row + 1 };
    if failed.in_a_row >= FAILURES {
        *failed = Failures {
            in_a_row: 0,
            until: Some(Instant::now() + LEFT_ALONE),
        };
    }
}

/// The toxicity of the text out of a hundred, when it reaches what the server
/// has its staff look at. `None` on a server that didn't turn AegisAI on.
pub(super) async fn over_the_limit(
    db: &ADb,
    data_id: &str,
    text: &str,
) -> Result<Option<i64>, DbErr> {
    let Some(aegis) = AEGIS.as_ref() else {
        return Ok(None);
    };
    let settings = search!(config::Entity => GuildId eq data_id, Enabled eq true)
        .first(db)
        .await?;
    let Some(settings) = settings.filter(|_| !is_left_alone()) else {
        return Ok(None);
    };
    let scored = aegis.score(cut_text(text, LONGEST_TEXT)).await;
    count(scored.is_ok());
    let score = match scored {
        Ok(score) => score * 100.0,
        Err(why) => {
            tracing::warn!(
                why,
                data_id,
                "AegisAI indisponible : texte accepté sans score"
            );
            return Ok(None);
        }
    };
    let is_over = score >= f64::from(settings.review_threshold);
    Ok(is_over.then(|| score.round() as i64))
}

impl Aegis {
    /// Between 0 and 1. The text never joins what AegisAI learns from.
    async fn score(&self, text: &str) -> Result<f64, String> {
        #[derive(Deserialize)]
        struct Scan {
            toxic: Toxic,
        }
        #[derive(Deserialize)]
        struct Toxic {
            toxicity: f64,
        }

        let sent = self
            .http
            .post(format!("{}/scan", self.address))
            .header("Authorization", format!("Aegis {}", self.key))
            .json(&json!({ "text": text, "save": false }))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        let answer = sent.map_err(|error| error.without_url().to_string())?;
        let scan: Scan = answer.json().await.map_err(|error| error.to_string())?;
        let score = scan.toxic.toxicity;
        if (0.0..=1.0).contains(&score) {
            Ok(score)
        } else {
            Err(format!("score inattendu : {score}"))
        }
    }
}
