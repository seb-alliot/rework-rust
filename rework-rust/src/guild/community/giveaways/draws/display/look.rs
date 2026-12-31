//! How a draw looks and what it promises: the settings of the server under its own
//! changes, the roles with more chances and the item it gives.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    sea_orm::Condition,
    translation::Lang,
};

use crate::{
    appearance::{self, WrittenByBot},
    settings::{self, InForce},
};
use base_discord::server_content::emojis::Emojis;
use entities_community_life::{clan, giveaway::Model};
use entities_games::rpg_item as item;
use entities_servers::guild;
use guild_core::network::data_server_of;

/// The settings of the server, read once for all the draws to write.
pub(in crate::draws) struct Settings {
    guild_id: String,
    pub in_force: InForce,
    /// The roles of the clans that won the last season, when it favours them.
    winning_roles: Vec<String>,
}

/// A draw as it is shown and drawn.
pub(in crate::draws) struct Look {
    pub lang: Lang,
    pub french: bool,
    /// The colours and texts, by the names the dashboard knows.
    appearance: Map<String, Value>,
    /// The roles with more chances, and how many each gives.
    pub extra_chances: Vec<(String, i64)>,
    /// Whether the announcement names those roles.
    pub names_roles: bool,
    /// Whether the linked accounts of a member count for one.
    pub folds_linked: bool,
    /// The members the staff keeps out of the draws.
    pub blocked: Vec<String>,
    /// Whether the button to enter tells how many did.
    pub counts_entrants: bool,
    /// Whether a button lists those who entered.
    pub lists_entrants: bool,
    /// The item given, by its emoji and its name; empty without one, or once gone.
    pub item: String,
    /// What draws the emojis of the bot in the texts.
    pub emojis: Emojis,
    pub thresholds: Thresholds,
}

/// What the server asks of the members, for its refusals to name it.
#[derive(Clone, Copy, Default)]
pub(in crate::draws) struct Thresholds {
    pub account_days: i32,
    pub member_days: i32,
    pub level: i32,
}

impl Settings {
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let in_force = settings::in_force(engine, guild_id).await?;
        let shown = in_force.shown(guild_id);
        let clans_count = shown.clan_bonus_enabled && shown.clan_bonus_weight > 1;
        let winning_roles = if clans_count {
            winning_roles(&engine.db, guild_id).await
        } else {
            Vec::new()
        };
        Ok(Self {
            guild_id: guild_id.to_string(),
            in_force,
            winning_roles,
        })
    }

    /// The look of `draw` now: an item renamed since is shown under its new name.
    pub async fn look_of(&self, db: &ADb, draw: &Model) -> Result<Look, DbErr> {
        let shown = self.in_force.shown(&self.guild_id);
        let mut extra_chances: Vec<(String, i64)> = Vec::new();
        if !draw.ignore_bonuses {
            let chosen = shown.bonus_entries.iter();
            extra_chances.extend(chosen.map(|one| (one.role_id.to_string(), one.weight)));
            let weight = i64::from(shown.clan_bonus_weight);
            for role_id in &self.winning_roles {
                match extra_chances.iter_mut().find(|(known, _)| known == role_id) {
                    Some((_, known)) => *known = Ord::max(*known, weight),
                    None => extra_chances.push((role_id.clone(), weight)),
                }
            }
        }
        let item = match draw.rpg_item_id.as_deref() {
            Some(item_id) => shown_item(db, &self.guild_id, item_id).await?,
            None => None,
        };
        let (names_roles, folds_linked) = (shown.show_bonus_roles, shown.block_linked_accounts);
        let blocked = shown.blocked_user_ids.to_vec();
        let counts_entrants = shown.show_participant_count;
        let lists_entrants = shown.show_participants_button;
        let thresholds = Thresholds {
            account_days: shown.min_account_age_days,
            member_days: shown.min_member_age_days,
            level: shown.min_level,
        };
        let mut appearance = shown.appearance.into_owned();
        if let Some(changes) = &draw.style_overrides {
            appearance.extend(appearance::usable_appearance(changes));
        }
        Ok(Look {
            lang: self.in_force.lang(),
            french: self.in_force.french,
            appearance,
            extra_chances,
            names_roles,
            folds_linked,
            blocked,
            counts_entrants,
            lists_entrants,
            item: item.unwrap_or_default(),
            emojis: Emojis::of_discord().await,
            thresholds,
        })
    }
}

impl Look {
    pub async fn read(engine: &AEngine, guild_id: &str, draw: &Model) -> Result<Self, DbErr> {
        let settings = Settings::read(engine, guild_id).await?;
        settings.look_of(&engine.db, draw).await
    }

    /// The text or the colour `key`, empty for none.
    pub fn text(&self, key: &str) -> &str {
        let text = self.appearance.get(key).and_then(Value::as_str);
        text.unwrap_or_default()
    }

    pub fn labels(&self) -> &'static WrittenByBot {
        appearance::written_by_bot(self.french)
    }
}

/// The roles of the clans that won the last season: several when it ended on a tie. A
/// draw goes on without them.
async fn winning_roles(db: &ADb, guild_id: &str) -> Vec<String> {
    let read = async {
        let kept: Option<(bool, Option<String>)> = guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::ClanRewardGiveaway,
                guild::Column::LastWinningClanId,
            ])
            .into_tuple()
            .one(db)
            .await?;
        let Some((true, Some(winners))) = kept else {
            return Ok(Vec::new());
        };
        let clan_ids = winners
            .split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty());
        clan::Entity::find()
            .select_only()
            .column(clan::Column::RoleId)
            .filter(clan::Column::Id.is_in(clan_ids))
            .filter(clan::Column::RoleId.ne(""))
            .into_tuple::<String>()
            .all(db)
            .await
    };
    let roles: Result<Vec<String>, DbErr> = read.await;
    roles.unwrap_or_else(|error| {
        tracing::error!(%error, guild_id, "rôles des clans vainqueurs non lus");
        Vec::new()
    })
}

/// An item of the server, or one the game ships with; `None` for any other.
pub(in crate::draws) async fn shown_item(
    db: &ADb,
    guild_id: &str,
    item_id: &str,
) -> Result<Option<String>, DbErr> {
    let data_id = data_server_of(db, guild_id, item::Entity).await;
    let found: Option<(String, String)> = item::Entity::find_by_id(item_id)
        .select_only()
        .columns([item::Column::Emoji, item::Column::Name])
        .filter(
            Condition::any()
                .add(item::Column::GuildId.is_null())
                .add(item::Column::GuildId.eq(data_id)),
        )
        .into_tuple()
        .one(db)
        .await?;
    Ok(found.map(|(emoji, name)| format!("{emoji} {name}").trim_start().to_string()))
}
