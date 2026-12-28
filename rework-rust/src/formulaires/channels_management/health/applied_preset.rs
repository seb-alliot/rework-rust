//! `POST /dashboard/{guild_id}/channel-health`: the limits of a preset, all at
//! once (`pages::dashboard::configuration::channel_health`). The form is written
//! by hand: a preset is no column.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_database::db::{create_or_change, read_column};
use entities_channels::channel_health_config as config;
use entities_servers::guild;

/// What a preset sets, always together. `overload_msg_per_hour` is compared by
/// the bot to a day's messages, whatever its name says.
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub analysis_period_days: i32,
    pub overload_msg_per_hour: i32,
    pub overload_unique_users: i32,
    pub underused_msg_per_day: i32,
    pub underused_unique_users: i32,
    pub dead_msg_per_week: i32,
}

/// The one advised, and where a server starts.
pub const BALANCED: &str = "balanced";

/// The presets, by the name the page sends.
pub const PRESETS: [(&str, Limits); 3] = [
    (
        "lenient",
        Limits {
            analysis_period_days: 30,
            overload_msg_per_hour: 200,
            overload_unique_users: 120,
            underused_msg_per_day: 2,
            underused_unique_users: 2,
            dead_msg_per_week: 1,
        },
    ),
    (
        BALANCED,
        Limits {
            analysis_period_days: 14,
            overload_msg_per_hour: 120,
            overload_unique_users: 80,
            underused_msg_per_day: 5,
            underused_unique_users: 3,
            dead_msg_per_week: 2,
        },
    ),
    (
        "strict",
        Limits {
            analysis_period_days: 7,
            overload_msg_per_hour: 60,
            overload_unique_users: 40,
            underused_msg_per_day: 10,
            underused_unique_users: 5,
            dead_msg_per_week: 5,
        },
    ),
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AppliedPreset {
    pub form: Forms,
}

impl AppliedPreset {
    pub const NAME: &'static str = "applied_preset";

    /// Gives the server `guild_id` the limits of the preset. One saving its
    /// settings for the first time leaves its trap channel out of the analysis:
    /// nobody writes there, on purpose.
    pub async fn apply(&self, db: &ADb, guild_id: &str) -> Result<(), DbErr> {
        let sent = self.cleaned::<String>("preset").unwrap_or_default();
        let Some((_, limits)) = PRESETS.into_iter().find(|(name, _)| *name == sent) else {
            return Ok(());
        };
        let mut row = config::ActiveModel {
            guild_id: Set(guild_id.to_string()),
            analysis_period_days: Set(limits.analysis_period_days),
            overload_msg_per_hour: Set(limits.overload_msg_per_hour),
            overload_unique_users: Set(limits.overload_unique_users),
            underused_msg_per_day: Set(limits.underused_msg_per_day),
            underused_unique_users: Set(limits.underused_unique_users),
            dead_msg_per_week: Set(limits.dead_msg_per_week),
            ..Default::default()
        };
        let saved = search!(config::Entity => GuildId eq guild_id)
            .first(db)
            .await?;
        if saved.is_none() {
            let trap: Option<Option<String>> = read_column::<guild::Entity, _>(
                db,
                guild::Column::HoneypotChannelId,
                (guild::Column::Id, guild_id),
            )
            .await?;
            if let Some(trap) = trap.flatten() {
                row.excluded_channel_ids = Set(Some(vec![trap]));
            }
        }
        create_or_change(db, row, &[config::Column::GuildId]).await?;
        Ok(())
    }
}

impl FormAccess for AppliedPreset {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let mut preset = ChoiceField::new("preset");
        for (name, _) in PRESETS {
            preset = preset.add_choice(name, "");
        }
        form.field(&preset);
        if let Some(preset) = form.field_mut("preset") {
            preset.set_required(true, Some(&t("api.channel_health_invalid")));
        }
    }
}

#[async_trait]
impl RuniqueForm for AppliedPreset {}
