//! The automatic answers of a server, kept ready: they are tried on every message.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::{DerivePartialModel, ExprTrait};

use crate::auto_response_writes::{LONGEST_PATTERN, PATTERN};
use base_database::{data_server::data_server, db::now};
use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use base_writing::staff_patterns::Pattern;
use entities_automations::auto_response::{Column, Entity};

const ON_MESSAGES: &str = "MESSAGE";
/// How long they are believed without asking Redis again.
const FRESH_FOR: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);
/// How long Redis keeps them, in seconds, when nobody says they changed.
const KEPT_FOR: u64 = 300;
/// How much of a text a pattern is tried on.
const LONGEST_TEXT: usize = 1000;

/// An automatic answer as the staff set it.
#[derive(PartialEq, Serialize, Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "Entity")]
pub struct RuleSettings {
    pub id: String,
    pub trigger: String,
    pub match_type: String,
    pub response: Option<String>,
    pub role_id_to_add: Option<String>,
    pub role_id_to_remove: Option<String>,
    pub delete_trigger: bool,
    pub close_ticket: bool,
    pub allowed_role_ids: Option<Vec<String>>,
    pub banned_role_ids: Option<Vec<String>>,
    pub allowed_channel_ids: Option<Vec<String>>,
    pub banned_channel_ids: Option<Vec<String>>,
    pub reactions: Option<Vec<String>>,
    pub actions: Option<Value>,
    pub response_destination: String,
    pub response_channel_id: Option<String>,
    pub relay_to_staff_server: bool,
    pub cooldown_seconds: i32,
    pub cooldown_scope: String,
}

/// The same, ready to be tried on a text.
pub struct Rule {
    pub settings: RuleSettings,
    trigger: Trigger,
}

/// What a text is compared to; the words are in small letters.
enum Trigger {
    Exact(String),
    Contains(String),
    Pattern(Pattern),
    /// A pattern that can't be read, or a comparison nobody knows.
    Never,
}

impl Rule {
    pub fn new(settings: RuleSettings) -> Self {
        let words = || settings.trigger.to_lowercase();
        let trigger = match settings.match_type.as_str() {
            "EXACT" => Trigger::Exact(words()),
            "CONTAINS" => Trigger::Contains(words()),
            PATTERN => Pattern::read(&settings.trigger, LONGEST_PATTERN).map_or_else(
                || {
                    tracing::warn!(rule = %settings.id, "motif de réponse automatique illisible, règle ignorée");
                    Trigger::Never
                },
                Trigger::Pattern,
            ),
            _ => Trigger::Never,
        };
        Self { settings, trigger }
    }

    pub fn matches(&self, text: &Text<'_>) -> bool {
        match &self.trigger {
            Trigger::Exact(words) => text.lower == *words,
            Trigger::Contains(words) => text.lower.contains(words),
            Trigger::Pattern(pattern) => pattern.is_found(text.written, LONGEST_TEXT),
            Trigger::Never => false,
        }
    }
}

/// A text the rules are tried on, put in small letters once for all of them.
pub struct Text<'a> {
    written: &'a str,
    lower: String,
}

impl<'a> Text<'a> {
    pub fn new(written: &'a str) -> Self {
        Self {
            written,
            lower: written.to_lowercase(),
        }
    }
}

struct Known {
    rules: Arc<[Rule]>,
    read_at: Instant,
}

/// The rules on messages, by server.
static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);

/// The rules on the messages of the server, the oldest first, up to ten seconds late. A
/// server without any is known as such too.
pub async fn on_messages(engine: &AEngine, guild_id: &str) -> Result<Arc<[Rule]>, DbErr> {
    let before = {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let before = known.get_mut(guild_id);
        match before {
            Some(before) if before.read_at.elapsed() <= FRESH_FOR => {
                return Ok(before.rules.clone());
            }
            // Read again by this message only: the others go on with what was known.
            Some(before) => {
                before.read_at = Instant::now();
                Some(before.rules.clone())
            }
            None => None,
        }
    };
    let settings = read(engine, guild_id).await?;
    let is_same = |rules: &Arc<[Rule]>| {
        let known = rules.iter().map(|rule| &rule.settings);
        Iterator::eq(known, &settings)
    };
    let rules = match before {
        // Their patterns are ready already.
        Some(rules) if is_same(&rules) => rules,
        _ => settings.into_iter().map(Rule::new).collect(),
    };
    let kept = Known {
        rules: rules.clone(),
        read_at: Instant::now(),
    };
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    known.insert(guild_id.to_string(), kept);
    Ok(rules)
}

/// As Redis keeps them, else as the database says.
async fn read(engine: &AEngine, guild_id: &str) -> Result<Vec<RuleSettings>, DbErr> {
    let data_id = data_server(&engine.db, guild_id).await;
    let key = key_of(&data_id);
    if let Some(kept) = kept_as(engine, &key).await {
        return Ok(kept);
    }
    let rules: Vec<RuleSettings> = search!(
        Entity =>
        GuildId eq data_id.as_str(),
        Enabled eq true,
        TriggerType eq ON_MESSAGES,
        asc CreatedAt,
        asc Id
    )
    .into_select()
    .into_partial_model()
    .all(&engine.db)
    .await?;
    keep(engine, &key, &rules, KEPT_FOR).await;
    Ok(rules)
}

/// Forgets the rules `data_id` keeps for all its network: one of them changed.
pub(crate) async fn forget(engine: &AEngine, data_id: &str) {
    forget_key(engine, &key_of(data_id)).await;
}

fn key_of(data_id: &str) -> String {
    format!("guild:{data_id}:auto_responses")
}

/// Counts one more use of the rule; a failure is only logged.
pub async fn count_use(db: &ADb, rule_id: &str) {
    let counted = Entity::update_many()
        .col_expr(Column::UsageCount, Expr::col(Column::UsageCount).add(1))
        .col_expr(Column::LastUsedAt, Expr::value(now()))
        .filter(Column::Id.eq(rule_id))
        .exec(db)
        .await;
    if let Err(error) = counted {
        tracing::warn!(%error, rule = rule_id, "réponse automatique non comptée");
    }
}
