//! `/prestige-admin`: the settings of the ranking, its events, the roles of its tiers and
//! the points given by hand.
use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{panel, refuse};
use base_database::{db::now, ranked_settings};
use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use base_writing::format::grouped_number;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::{CommandCall, Suggestion},
};
use entities_progression::{ranked_config, ranked_member::Entity};
use guild_core::network::data_server_of;
use guild_prestige::{
    change_settings,
    events::{self, NewEvent},
    ladder::{self, Ladder},
    member_points,
    overview::{Figures, usual_settings},
    tier_roles,
};

const MOST_SUGGESTED: usize = 25;
const USUAL_MULTIPLIER: f64 = 2.0;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse(call, "b5_guild_only").await;
    };
    call.answer_later_privately().await?;
    let order = Order {
        call,
        guild_id,
        data_id: &data_server_of(&call.engine.db, guild_id, Entity).await,
    };
    let done = match call.path()[..] {
        ["setup"] => order.set_up().await?,
        ["decay"] => order.set_decay().await?,
        ["event"] => order.start_event().await?,
        ["role"] => order.tie_role().await?,
        ["adjust"] => order.give_points().await?,
        _ => order.shown().await?,
    };
    call.edit_answer(&done).await
}

/// The tiers of the server whose name or key holds what is typed.
pub async fn suggest_tiers(call: &CommandCall) -> Result<(), Failed> {
    let ladder = match call.guild_id.as_deref() {
        Some(guild_id) => {
            let db = &call.engine.db;
            let data_id = data_server_of(db, guild_id, Entity).await;
            let settings = ranked_settings::settings(db, &data_id).await;
            let settings = settings.unwrap_or_else(|error| {
                tracing::warn!(%error, guild_id, "échelle du prestige illisible");
                None
            });
            ladder::in_force(settings.as_ref())
        }
        None => ladder::in_force(None),
    };
    let typed = call.typed().map_or("", |(_, text)| text).to_lowercase();
    let suggestions: Vec<Suggestion> = ladder
        .iter()
        .filter(|tier| {
            [&tier.name, &tier.key]
                .iter()
                .any(|text| text.to_lowercase().contains(&typed))
        })
        .take(MOST_SUGGESTED)
        .map(|tier| Suggestion {
            name: format!("{} ({} RP)", tier.name, tier.min_rp),
            value: tier.key.clone(),
        })
        .collect();
    call.suggest(&suggestions).await
}

/// What the staff asked, on which server.
struct Order<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
    /// The server whose data it uses.
    data_id: &'a str,
}

impl Order<'_> {
    fn said(&self, name: &str) -> String {
        said(self.call.lang, name)
    }

    fn said_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, name, values)
    }

    fn unknown_tier(&self, key: &str) -> Message {
        Message::text(self.said_with("b5_prestigeadmin_unknown_tier", &[("tier", key)]))
    }

    async fn settings(&self) -> Result<Option<ranked_config::Model>, DbErr> {
        ranked_settings::settings(&self.call.engine.db, self.data_id).await
    }

    async fn ladder(&self) -> Result<Ladder, DbErr> {
        Ok(ladder::in_force(self.settings().await?.as_ref()))
    }

    /// Saves the settings that were typed; those left out stay as they were.
    async fn save(
        &self,
        typed: [(&str, Option<Value>); 4],
    ) -> Result<change_settings::ShownSettings, Failed> {
        let typed = typed.into_iter();
        let sent: Map<String, Value> = typed
            .filter_map(|(name, value)| Some((name.to_string(), value?)))
            .collect();
        let (engine, sent) = (&self.call.engine, Value::Object(sent));
        let saved = change_settings::apply_all(engine, self.guild_id, &sent).await?;
        Ok(saved.config)
    }

    async fn set_up(&self) -> Result<Message, Failed> {
        let call = self.call;
        let channel = call.channel("salon_annonces");
        self.save([
            ("enabled", call.boolean("active").map(Value::from)),
            ("rpPerXp", call.number("rp_par_xp").map(Value::from)),
            (
                "dailyRpCap",
                call.integer("plafond_journalier").map(Value::from),
            ),
            (
                "announceChannelId",
                channel.map(|channel| json!(channel.id)),
            ),
        ])
        .await?;
        Ok(Message::text(self.said("b5_prestigeadmin_saved")))
    }

    async fn set_decay(&self) -> Result<Message, Failed> {
        let call = self.call;
        let floor = call.text("palier_plancher").filter(|key| !key.is_empty());
        if let Some(floor) = floor
            && ladder::by_key(Some(floor), &self.ladder().await?).is_none()
        {
            return Ok(self.unknown_tier(floor));
        }
        let saved = self
            .save([
                ("decayEnabled", call.boolean("active").map(Value::from)),
                (
                    "decayGraceDays",
                    call.integer("jours_tolerance").map(Value::from),
                ),
                (
                    "decayRpPerDay",
                    call.integer("rp_par_jour").map(Value::from),
                ),
                ("decayFloorTierKey", floor.map(Value::from)),
            ])
            .await?;
        let summary = self.decay_of(
            saved.decay_enabled,
            saved.decay_rp_per_day,
            saved.decay_grace_days,
        );
        let values = [("summary", summary.as_str())];
        Ok(Message::text(
            self.said_with("b5_prestigeadmin_decay_saved", &values),
        ))
    }

    fn decay_of(&self, is_on: bool, points: i32, grace_days: i32) -> String {
        if !is_on {
            return self.said("b5_prestigeadmin_status_decay_off");
        }
        self.said_with(
            "b5_prestigeadmin_status_decay_value",
            &[
                ("rp", &points.to_string()),
                ("grace", &grace_days.to_string()),
            ],
        )
    }

    async fn start_event(&self) -> Result<Message, Failed> {
        let call = self.call;
        let kind = call.text("type").unwrap_or("CUSTOM");
        let usual_name = match kind {
            "MESSAGE_RUSH" => "Message Rush",
            "REACTION_STORM" => "Reaction Storm",
            "VOCAL_TIME" => "Vocal Time",
            _ => "Custom",
        };
        // Discord holds it between five minutes and a day.
        let minutes = call.integer("duree_minutes").unwrap_or(0);
        let channel_id = call.channel("salon").map(|channel| channel.id.to_string());
        let starts_at = now();
        let event = NewEvent {
            kind,
            name: call.text("nom").unwrap_or(usual_name),
            multiplier: call.number("multiplicateur").unwrap_or(USUAL_MULTIPLIER),
            starts_at,
            ends_at: starts_at + TimeDelta::minutes(minutes),
            announce_channel_id: channel_id.as_deref(),
            created_by: Some(&call.user_id),
        };
        let event = events::plan(&call.engine, self.guild_id, event).await?;
        Ok(Message::text(self.said_with(
            "b5_prestigeadmin_event_created",
            &[
                ("name", &event.name),
                ("multiplier", &format!("{:.1}", event.multiplier)),
                ("minutes", &minutes.to_string()),
            ],
        )))
    }

    async fn tie_role(&self) -> Result<Message, Failed> {
        let engine = &self.call.engine;
        let key = self.call.text("palier").unwrap_or_default();
        let settings = self.settings().await?;
        let ladder = ladder::in_force(settings.as_ref());
        let Some(tier) = ladder::by_key(Some(key), &ladder) else {
            return Ok(self.unknown_tier(key));
        };
        let Some(role) = self.call.role("role") else {
            tier_roles::forget_role(engine, self.guild_id, key).await?;
            let values = [("tier", tier.name.as_str())];
            return Ok(Message::text(
                self.said_with("b5_prestigeadmin_role_removed", &values),
            ));
        };
        let role_id = role.id.to_string();
        let server = (self.guild_id, self.data_id);
        tier_roles::give_role(engine, server, settings.as_ref(), key, &role_id).await?;
        Ok(Message::text(self.said_with(
            "b5_prestigeadmin_role_set",
            &[("tier", &tier.name), ("role", &format!("<@&{role_id}>"))],
        )))
    }

    async fn give_points(&self) -> Result<Message, Failed> {
        let call = self.call;
        let Some(target) = call.member("membre") else {
            return Err(Failed::Undelivered("membre de /prestige-admin introuvable"));
        };
        let user_id = target.user.id.to_string();
        let delta = call.integer("rp").unwrap_or(0);
        let reason = call.text("motif");
        let moved =
            member_points::give(&call.engine, self.guild_id, &user_id, delta, reason).await?;
        let Some(moved) = moved else {
            return Ok(Message::text(self.said("b5_prestigeadmin_adjust_noop")));
        };
        Ok(Message::text(self.said_with(
            "b5_prestigeadmin_adjusted",
            &[
                ("member", &format!("<@{user_id}>")),
                ("delta", &format!("{:+}", moved.granted)),
                ("total", &grouped_number(i64::from(moved.rp_after), "fr")),
                ("tier", &moved.tier_after.name),
            ],
        )))
    }

    async fn shown(&self) -> Result<Message, Failed> {
        let db = &self.call.engine.db;
        let (settings, figures) =
            tokio::try_join!(self.settings(), Figures::read(db, self.data_id))?;
        let settings = settings.unwrap_or_else(|| usual_settings(self.data_id));

        let state = if settings.enabled {
            "b5_prestigeadmin_status_enabled"
        } else {
            "b5_prestigeadmin_status_disabled"
        };
        let cap = match settings.daily_rp_cap {
            cap @ 1.. => cap.to_string(),
            _ => self.said("b5_prestigeadmin_status_unlimited"),
        };
        let gains = self.said_with(
            "b5_prestigeadmin_status_gains_value",
            &[
                ("rpPerXp", &settings.rp_per_xp.to_string()),
                ("reactionRp", &settings.reaction_rp.to_string()),
                ("cap", &cap),
            ],
        );
        let in_percent = |share: f64| (share * 100.0).round().to_string();
        let streaks = self.said_with(
            "b5_prestigeadmin_status_streaks_value",
            &[
                ("bonus", &in_percent(settings.streak_bonus_per_day)),
                ("max", &in_percent(settings.streak_max_bonus)),
                ("grace", &settings.streak_grace_days.to_string()),
            ],
        );
        let decay = self.decay_of(
            settings.decay_enabled,
            settings.decay_rp_per_day,
            settings.decay_grace_days,
        );
        let members = self.said_with(
            "b5_prestigeadmin_status_members_value",
            &[
                ("ranked", &figures.ranked.to_string()),
                ("streaks", &figures.in_streak.to_string()),
            ],
        );
        let lines = [
            ("b5_prestigeadmin_status_state", self.said(state)),
            ("b5_prestigeadmin_status_gains", gains),
            ("b5_prestigeadmin_status_streaks", streaks),
            ("b5_prestigeadmin_status_decay", decay),
            ("b5_prestigeadmin_status_members", members),
        ]
        .map(|(name, value)| format!("**{}** · {value}", self.said(name)));

        let emojis = Emojis::of_discord().await;
        let title = self.said("b5_prestigeadmin_status_title");
        let title = format!("{} {title}", emojis.draw(":trophy:"));
        Ok(panel(&emojis, PRIMARY, title, lines.join("\n")))
    }
}
