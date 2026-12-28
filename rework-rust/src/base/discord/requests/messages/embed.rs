//! An embed, as the bot writes one before it becomes a container.
use runique::{
    prelude::{
        Serialize,
        serde_json::{self, Value},
    },
    serde::Serializer,
};

/// An embed as Discord's API writes one, without what is empty. Its date isn't
/// shown once it is a container, in the bot either.
#[derive(Clone, Default, Serialize)]
pub struct Embed {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Where its title leads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub color: u32,
    /// Name, value, and whether it sits beside the others.
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "named_fields")]
    pub fields: Vec<(String, String, bool)>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "footer")]
    pub footer: Option<String>,
    /// The small picture beside the title.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "picture")]
    pub thumbnail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "picture")]
    pub image: Option<String>,
    /// In ISO 8601.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub timestamp: String,
}

/// Who an embed names above its title.
#[derive(Clone, Serialize)]
pub struct Author {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl Embed {
    pub fn written(&self) -> Value {
        serde_json::to_value(self).expect("an embed holds texts and numbers only")
    }
}

fn named_fields<S: Serializer>(
    fields: &[(String, String, bool)],
    out: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Field<'a> {
        name: &'a str,
        value: &'a str,
        inline: bool,
    }

    out.collect_seq(fields.iter().map(|(name, value, inline)| Field {
        name,
        value,
        inline: *inline,
    }))
}

fn footer<S: Serializer>(text: &Option<String>, out: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Footer<'a> {
        text: &'a Option<String>,
    }

    Footer { text }.serialize(out)
}

fn picture<S: Serializer>(url: &Option<String>, out: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Picture<'a> {
        url: &'a Option<String>,
    }

    Picture { url }.serialize(out)
}
