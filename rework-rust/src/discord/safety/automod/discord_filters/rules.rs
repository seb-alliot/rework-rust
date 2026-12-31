//! The rule of Discord's AutoMod a member set off.
use runique::prelude::{Arc, Deserialize, Duration, LazyLock};

use crate::native_rules::filters::{INVITATIONS, LINKS, MENTIONS, PROFANITY, SPAM, WORDS};
use base_discord::{
    DiscordError,
    requests::{
        api::as_bot,
        recent::{Recent, STALE_TTL},
    },
};

/// A member who insists sets the same one off again and again.
const FRESH_FOR: Duration = Duration::from_secs(60);
/// Under Discord's numbers.
const BLOCK: u8 = 1;

#[derive(Deserialize)]
pub struct Rule {
    pub name: String,
    actions: Vec<Action>,
}

#[derive(Deserialize)]
struct Action {
    #[serde(rename = "type")]
    kind: u8,
}

static RULES: LazyLock<Recent<Option<Rule>>> = LazyLock::new(|| Recent::new(FRESH_FOR, STALE_TTL));

impl Rule {
    /// Whether it holds the messages back.
    pub fn blocks(&self) -> bool {
        self.actions.iter().any(|action| action.kind == BLOCK)
    }

    pub fn does_several(&self) -> bool {
        self.actions.len() > 1
    }

    /// Whether Kotbo wrote it, and not the staff of the server.
    pub fn is_of_kotbo(&self) -> bool {
        let own = [SPAM, MENTIONS, LINKS, WORDS, PROFANITY, INVITATIONS];
        own.iter().any(|rule| rule.name == self.name)
    }
}

/// `None` for one that is gone, or that the bot may not read.
pub async fn read(guild_id: &str, rule_id: &str) -> Result<Arc<Option<Rule>>, DiscordError> {
    let path = format!("/guilds/{guild_id}/auto-moderation/rules/{rule_id}");
    let asked = async {
        match as_bot(&path).await {
            Ok(rule) => Ok(Some(rule)),
            Err(DiscordError::Refused(403 | 404)) => Ok(None),
            Err(error) => Err(error),
        }
    };
    RULES.get(rule_id, false, asked).await
}
