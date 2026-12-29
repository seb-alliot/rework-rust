//! What the server allows of an appeal: the sanctions that can be contested, how long
//! after a refusal, and with which form.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use base_writing::sent_values::number;
use entities_sanctions::{
    ban_appeal_config::{Entity, Model},
    ban_appeal_sanction as contested,
};

/// In the order the pages list them.
const CONTESTABLE: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];
const USUAL_COOLDOWN: i64 = 30;
const USUAL_MOST: i32 = 3;

/// The settings of a server; one that never saved any has the usual ones.
pub struct ServerRules(pub Option<Model>);

impl ServerRules {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let saved = search!(Entity => GuildId eq guild_id).first(db).await?;
        Ok(Self(saved))
    }

    pub fn is_open(&self) -> bool {
        self.0.as_ref().is_some_and(|saved| saved.enabled)
    }

    /// The kinds of sanction that can be contested: bans alone when none was chosen.
    pub fn contestable(&self) -> Vec<&'static str> {
        let chosen = self
            .0
            .as_ref()
            .and_then(|saved| saved.appealable_types.as_ref());
        match chosen {
            Some(chosen) if !chosen.is_empty() => CONTESTABLE
                .into_iter()
                .filter(|kind| chosen.iter().any(|chosen| chosen.db_value() == *kind))
                .collect(),
            _ => vec!["BAN"],
        }
    }

    /// The most sanctions contested at once.
    pub fn most_at_once(&self) -> usize {
        let most = self.0.as_ref().map(|saved| saved.max_sanctions_per_appeal);
        usize::try_from(most.unwrap_or(USUAL_MOST).clamp(1, 10)).unwrap_or(1)
    }

    /// How many days after a refusal another appeal about this kind is taken.
    fn cooldown_of(&self, kind: &str) -> i64 {
        let by_kind = self
            .0
            .as_ref()
            .and_then(|saved| saved.cooldown_by_type.as_ref());
        let own = by_kind.and_then(|by_kind| number(by_kind.get(kind)));
        match own.filter(|days| days.is_finite() && *days >= 0.0) {
            Some(days) => days.round() as i64,
            None => self.usual_cooldown(),
        }
    }

    fn usual_cooldown(&self) -> i64 {
        let days = self.0.as_ref().map(|saved| i64::from(saved.cooldown_days));
        days.unwrap_or(USUAL_COOLDOWN)
    }

    /// The longest of the cooldowns of what the appeal contested.
    pub async fn cooldown_after(&self, db: &ADb, appeal_id: &str) -> Result<i64, DbErr> {
        let kinds: Vec<contested::SanctionType> =
            search!(contested::Entity => AppealId eq appeal_id)
                .into_select()
                .select_only()
                .column(contested::Column::SanctionType)
                .into_tuple()
                .all(db)
                .await?;
        let longest = kinds.iter().map(|kind| self.cooldown_of(kind.db_value()));
        Ok(longest.max().unwrap_or_else(|| self.usual_cooldown()))
    }

    /// The form for the kinds contested: the first of them with one of its own, else
    /// the usual one.
    pub fn form_for(&self, kinds: &[&str]) -> Option<String> {
        let saved = self.0.as_ref()?;
        let own = |kind: &&str| {
            let form = saved.form_id_by_type.as_ref()?.get(*kind)?;
            form.as_str().filter(|form| !form.trim().is_empty())
        };
        let own = CONTESTABLE
            .iter()
            .filter(|kind| kinds.contains(kind))
            .find_map(own);
        own.map(str::to_string).or_else(|| saved.form_id.clone())
    }

    /// Whether who gave a sanction may not judge it.
    pub fn excludes_who_sanctioned(&self) -> bool {
        self.0
            .as_ref()
            .is_none_or(|saved| saved.exclude_issuing_moderator)
    }

    /// Where the staff reads the appeals, on this server or on theirs.
    pub fn staff_channel(&self) -> Option<&str> {
        let channel = self.0.as_ref()?.staff_channel_id.as_deref();
        channel.filter(|channel| !channel.is_empty())
    }

    /// The text the server wrote, if it wrote one.
    pub fn own_text(&self, text: impl Fn(&Model) -> Option<&str>) -> Option<&str> {
        let text = text(self.0.as_ref()?);
        text.filter(|text| !text.is_empty())
    }

    pub fn forms_by_kind(&self) -> Option<&Value> {
        self.0.as_ref()?.form_id_by_type.as_ref()
    }
}
