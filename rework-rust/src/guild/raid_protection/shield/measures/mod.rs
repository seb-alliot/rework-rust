//! What each level of Shield does, all of it kept going down: a higher verification and the
//! captcha at 4, the private messages closed at 3, the raid mode without a captcha at 2,
//! and the server locked at 1.
//!
//! What Shield turned on itself is kept: going back up undoes that alone, never what the
//! staff had turned on by hand.
// Bot: shieldService.ts, `setShieldLevel`.
mod on_discord;

use runique::{
    prelude::{serde_json, *},
    translation::Lang,
    utils::aliases::ADb,
};

use super::levels::{Level, has_captcha};
use crate::emergency;
use base_database::db::now;
use base_discord::{
    rights::{
        permissions::{
            ADD_REACTIONS, ATTACH_FILES, CREATE_PRIVATE_THREADS, CREATE_PUBLIC_THREADS,
            MANAGE_GUILD, MANAGE_ROLES, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS,
            SEND_VOICE_MESSAGES, SPEAK, USE_APPLICATION_COMMANDS,
        },
        reach::BotReach,
    },
    server_content::server::{self, Server},
};
use base_web::response::Failure;
use entities_protection::raid_protection_config::{ActiveModel, Model};
use guild_moderation::bot_texts::said;

/// What everybody loses at the first level.
const LOCKED: u128 = SEND_MESSAGES
    | SEND_MESSAGES_IN_THREADS
    | ADD_REACTIONS
    | CREATE_PUBLIC_THREADS
    | CREATE_PRIVATE_THREADS
    | SEND_VOICE_MESSAGES
    | ATTACH_FILES
    | SPEAK
    | USE_APPLICATION_COMMANDS;

/// How Discord checks the newcomers, under its numbers.
const MEDIUM: u8 = 2;
const HIGH: u8 = 3;
const VERY_HIGH: u8 = 4;

/// What Shield turned on itself, as the bot writes it.
#[derive(Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct Undo {
    /// The verification before the first alert.
    #[serde(skip_serializing_if = "Option::is_none")]
    verification_before: Option<u8>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    captcha_enabled: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    dm_lock: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    raid_mode: bool,
    /// The permissions taken from everybody, in one number.
    #[serde(skip_serializing_if = "Option::is_none")]
    locked_bits: Option<String>,
}

impl Undo {
    fn of(settings: &Model) -> Result<Self, Failure> {
        let kept = settings.shield_state.clone();
        Ok(kept
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }

    fn written(&self) -> Result<Option<serde_json::Value>, Failure> {
        if *self == Self::default() {
            return Ok(None);
        }
        Ok(Some(serde_json::to_value(self)?))
    }
}

/// A level being applied: each measure is tried by itself, and one Discord refuses is only
/// told in `warnings`.
struct Change<'a> {
    db: &'a ADb,
    level: Level,
    server: &'a Server,
    reach: BotReach,
    lang: Lang,
    undo: Undo,
    warnings: Vec<String>,
}

/// Applies `level` on behalf of `user_id`: the settings as saved, and what couldn't be done.
pub(super) async fn apply(
    db: &ADb,
    server: &Server,
    before: Model,
    level: Level,
    (user_id, lang): (&str, Lang),
) -> Result<(Model, Vec<String>), Failure> {
    let mut change = Change {
        db,
        level,
        server,
        reach: BotReach::on(server.id()).await?,
        lang,
        undo: Undo::of(&before)?,
        warnings: Vec::new(),
    };
    let was = before.clone();
    let verification = change.plan_verification(has_captcha(&was));
    let mut row: ActiveModel = before.into();
    change.plan_settings(&was, &mut row);
    let taken = change.plan_lock();
    row.shield_level = Set(level.number());
    row.shield_changed_at = Set(Some(now()));
    row.shield_changed_by = Set(Some(user_id.to_string()));
    // Written before Discord is asked: what is about to be taken can then always be given
    // back.
    row.shield_state = Set(change.undo.written()?);
    let saved = row.update(db).await?;

    change.verify(verification).await;
    change.close(&was, &saved, user_id).await;
    let kept = change.undo.clone();
    change.lock(taken).await;
    if change.undo == kept {
        return Ok((saved, change.warnings));
    }
    let state = change.undo.written()?;
    let row = ActiveModel {
        shield_state: Set(state),
        ..saved.into()
    };
    Ok((row.update(db).await?, change.warnings))
}

impl Change<'_> {
    fn warn(&mut self, about: &str) {
        let key = format!("x8_shield_warn_{about}");
        self.warnings.push(said(self.lang, &key, &[]));
    }

    /// The verification to ask for; none when it is right already, or out of reach.
    fn plan_verification(&mut self, has_captcha: bool) -> Option<u8> {
        if !self.reach.has(MANAGE_GUILD) {
            self.warn("manage_guild");
            return None;
        }
        let current = u8::try_from(self.server.protection.verification_level).unwrap_or(MEDIUM);
        let is_calm = self.level.number() == 5;
        if !is_calm && self.undo.verification_before.is_none() {
            self.undo.verification_before = Some(current);
        }
        let wanted = match self.level.number() {
            5 => self.undo.verification_before.unwrap_or(MEDIUM),
            4 if has_captcha => MEDIUM,
            4 => HIGH,
            _ => VERY_HIGH,
        };
        Some(wanted)
    }

    /// The settings of the bot the level turns on, or back off when Shield did.
    fn plan_settings(&mut self, was: &Model, row: &mut ActiveModel) {
        let number = self.level.number();
        let has_captcha = has_captcha(was);

        let wants_captcha = number <= 4 && has_captcha;
        if wants_captcha && !was.captcha_enabled {
            row.captcha_enabled = Set(true);
            self.undo.captcha_enabled = true;
        } else if !wants_captcha && self.undo.captcha_enabled {
            row.captcha_enabled = Set(false);
            self.undo.captcha_enabled = false;
        }
        if number <= 3 && !has_captcha {
            self.warn("no_captcha");
        }

        let wants_closed = number <= 3;
        if wants_closed && !was.dm_lock_enabled {
            let features = &self.server.protection.features;
            if features.iter().any(|feature| feature == "COMMUNITY") {
                row.dm_lock_enabled = Set(true);
                row.dm_lock_until = Set(None);
                self.undo.dm_lock = true;
            } else {
                self.warn("community");
            }
        } else if !wants_closed && self.undo.dm_lock {
            row.dm_lock_enabled = Set(false);
            row.dm_lock_until = Set(None);
            self.undo.dm_lock = false;
        }

        let wants_raid = number <= 2 && !has_captcha;
        if wants_raid && !was.raid_mode_active {
            emergency::set_raid_mode(row, true);
            self.undo.raid_mode = true;
        } else if !wants_raid && self.undo.raid_mode {
            emergency::set_raid_mode(row, false);
            self.undo.raid_mode = false;
        }
    }

    /// What is about to be taken from everybody, already noted as such.
    fn plan_lock(&mut self) -> Option<u128> {
        if self.level.number() != 1 || self.undo.locked_bits.is_some() {
            return None;
        }
        if !self.reach.has(MANAGE_ROLES) {
            self.warn("manage_roles");
            return None;
        }
        let taken = everyones(self.server) & LOCKED;
        self.undo.locked_bits = Some(taken.to_string());
        Some(taken)
    }
}

/// What the role everybody has gives.
fn everyones(server: &Server) -> u128 {
    let mut roles = server.roles.iter();
    let everyone = roles.find(|role| server.is_everyone(role));
    everyone.map_or(0, server::Role::permissions)
}
