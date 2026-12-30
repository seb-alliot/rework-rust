//! The cards the buttons of the journals open: those of `/role info`, `/channel info` and
//! `/emojis info`, which only the TypeScript bot writes.
use runique::prelude::{Deserialize, Duration, Serialize};

const LONGEST_WAIT: Duration = Duration::from_secs(10);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityCard<'a> {
    pub guild_id: &'a str,
    /// `role`, `channel` or `emoji`.
    pub kind: &'a str,
    pub id: &'a str,
    /// Who asks for it: it names them.
    pub user_id: &'a str,
    /// Whether they give the roles, and see more of them.
    pub is_moderator: bool,
    /// `fr` or `en`.
    pub locale: &'a str,
}

pub struct Card {
    pub title: String,
    pub description: Option<String>,
    pub color: u32,
    /// Name, value, and whether it sits beside the others.
    pub fields: Vec<(String, String, bool)>,
    pub footer: Option<String>,
    /// The address of its small picture.
    pub thumbnail: Option<String>,
}

/// `None` for what isn't on the server any more.
pub async fn entity_card(asked: &EntityCard<'_>) -> Result<Option<Card>, String> {
    #[derive(Deserialize)]
    struct Answer {
        embed: Option<Written>,
    }

    let answer: Answer = super::ask("logs/entity-card", asked, LONGEST_WAIT).await?;
    Ok(answer.embed.map(Card::from))
}

/// The embed, as Discord takes one.
#[derive(Deserialize)]
struct Written {
    title: String,
    description: Option<String>,
    color: u32,
    #[serde(default)]
    fields: Vec<Field>,
    footer: Option<Footer>,
    thumbnail: Option<Picture>,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: String,
    #[serde(default)]
    inline: bool,
}

#[derive(Deserialize)]
struct Footer {
    text: String,
}

#[derive(Deserialize)]
struct Picture {
    url: String,
}

impl From<Written> for Card {
    fn from(embed: Written) -> Self {
        let fields = embed.fields.into_iter();
        Self {
            title: embed.title,
            description: embed.description,
            color: embed.color,
            fields: fields
                .map(|field| (field.name, field.value, field.inline))
                .collect(),
            footer: embed.footer.map(|footer| footer.text),
            thumbnail: embed.thumbnail.map(|picture| picture.url),
        }
    }
}
