//! What the bot answers about the pages of the website.
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Answer {
    pub(super) pages: Vec<FeaturePage>,
    /// A page published rebuilds the website.
    pub(super) rebuild_configured: bool,
    pub(super) modules_without_seed: Vec<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct FeaturePage {
    pub(super) id: String,
    pub(super) key: String,
    pub(super) slug: InBoth<String>,
    pub(super) modules: Vec<String>,
    pub(super) content: InBoth<Written>,
    pub(super) published: bool,
    pub(super) position: i32,
    pub(super) updated_at: Option<DateTime<Utc>>,
    pub(super) missing: Vec<String>,
}

/// What is said in French and in English.
#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct InBoth<T> {
    pub(super) fr: T,
    pub(super) en: T,
}

/// A page in a language.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Written {
    pub(super) name: String,
    title: String,
    description: String,
    h1: String,
    lead: String,
    sections: Vec<Section>,
    faq: Vec<Question>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Section {
    h2: String,
    body: String,
    points: Vec<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Question {
    q: String,
    a: String,
}

impl FeaturePage {
    /// A new one, with a first section to write.
    pub(super) fn blank(position: i32) -> Self {
        let written = Written {
            sections: vec![Section::default()],
            ..Default::default()
        };
        Self {
            content: InBoth {
                fr: written.clone(),
                en: written,
            },
            position,
            ..Default::default()
        }
    }

    pub(super) fn said(&self) -> &str {
        match self.content.fr.name.as_str() {
            "" => &self.key,
            name => name,
        }
    }
}
