//! What became of the servers when all of them were made to follow the source.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use tools::writing::translated_texts::{text, text_with};

/// Under the French source, until the source changes again.
#[derive(Default, Serialize)]
pub struct Followed {
    /// What the page already shows is kept (`live_parts.js`).
    stays: bool,
    summary: Option<Summary>,
}

#[derive(Serialize)]
struct Summary {
    title: String,
    counts: String,
    left_title: String,
    left: Vec<Left>,
}

/// A server that won't get the announcements: its name is in bold in the line.
#[derive(Serialize)]
struct Left {
    before: String,
    server: String,
    after: String,
}

/// What the bot answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counted {
    pub total: i64,
    subscribed: i64,
    already_subscribed: i64,
    skipped: i64,
    failed: i64,
    #[serde(default)]
    results: Vec<Server>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    #[serde(default)]
    guild_name: String,
    status: String,
    reason: Option<String>,
}

impl Counted {
    /// `None` when the bot made no server follow it.
    pub fn read(answer: &Value) -> Option<Self> {
        serde_json::from_value(answer.clone()).ok()
    }

    /// The text `name` with the counts.
    pub fn told(&self, name: &str) -> String {
        let [subscribed, already, skipped, failed] = [
            self.subscribed,
            self.already_subscribed,
            self.skipped,
            self.failed,
        ]
        .map(|count| count.to_string());
        text_with(
            name,
            &[
                ("subscribed", &subscribed),
                ("already", &already),
                ("skipped", &skipped),
                ("failed", &failed),
            ],
        )
    }
}

impl Followed {
    /// Nothing changed of it.
    pub fn before() -> Self {
        Self {
            stays: true,
            summary: None,
        }
    }

    pub fn now(counted: Counted) -> Self {
        let [title, counts] = [
            text_with("cns_bc_sum_title", &[("n", &counted.total.to_string())]),
            counted.told("cns_bc_sum_counts"),
        ];
        let servers = counted.results.into_iter();
        let left: Vec<Left> = servers
            .filter(|server| matches!(server.status.as_str(), "SKIPPED" | "FAILED"))
            .map(Left::of)
            .collect();
        Self {
            stays: false,
            summary: Some(Summary {
                title,
                counts,
                left_title: text_with("cns_bc_sum_missing", &[("n", &left.len().to_string())]),
                left,
            }),
        }
    }
}

impl Left {
    fn of(server: Server) -> Self {
        let line = text("cns_bc_sum_line");
        let (before, after) = line.split_once("{server}").unwrap_or(("", &line));
        let reason = server
            .reason
            .unwrap_or_else(|| text("cns_bc_sum_impossible"));
        Self {
            before: before.to_string(),
            after: after.replace("{reason}", &reason),
            server: server.guild_name,
        }
    }
}
