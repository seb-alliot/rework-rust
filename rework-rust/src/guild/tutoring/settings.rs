//! `/tutoring/config`: how often a tutor reports, how long a trial lasts at
//! least and what the tutor sees of the newcomer's activity.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Doing, enter, note};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::IsoDate;
use entities_team::tutoring_config::{ActiveModel, Column, Entity, Model};
use guild_core::access::{InGuild, Own};

/// A length in days.
const DAYS: (f64, f64) = (1.0, 365.0);

type WriteDays = fn(&mut ActiveModel, i32);
type WriteSwitch = fn(&mut ActiveModel, bool);

/// The lengths and the switches, in the order the journal lists them.
static LENGTHS: [(&str, WriteDays); 3] = [
    ("reportIntervalDays", |settings, days| {
        settings.report_interval_days = Set(days);
    }),
    ("reminderDaysBefore", |settings, days| {
        settings.reminder_days_before = Set(days);
    }),
    ("minTestDays", |settings, days| {
        settings.min_test_days = Set(days);
    }),
];
static SWITCHES: [(&str, WriteSwitch); 2] = [
    ("showVocalActivity", |settings, on| {
        settings.show_vocal_activity = Set(on);
    }),
    ("showAbsences", |settings, on| {
        settings.show_absences = Set(on);
    }),
];
/// The one length that may be zero: no reminder at all.
const MAY_BE_ZERO: &str = "reminderDaysBefore";

/// A whole number of days sent as a number, `None` for anything else.
fn days(name: &str, sent: &Value) -> Option<i32> {
    let days = sent.as_f64().filter(|days| days.fract() == 0.0)?;
    let allowed = (DAYS.0..=DAYS.1).contains(&days) || (name == MAY_BE_ZERO && days == 0.0);
    allowed.then_some(days as i32)
}

/// The settings of a server, written with their defaults the first time
/// they are read. Two requests may write them at once: the second one
/// changes nothing.
pub(super) async fn of_server(db: &ADb, data_id: &str) -> Result<Model, DbErr> {
    if let Some(settings) = search!(Entity => GuildId eq data_id.to_string())
        .first(db)
        .await?
    {
        return Ok(settings);
    }
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id.to_string()),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    search!(Entity => GuildId eq data_id.to_string())
        .first(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("tutoring_configs {data_id}")))
}

/// The settings as the pages read them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownSettings<'a> {
    guild_id: &'a str,
    report_interval_days: i32,
    reminder_days_before: i32,
    min_test_days: i32,
    show_vocal_activity: bool,
    show_absences: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownSettings<'a> {
    fn from(settings: &'a Model) -> Self {
        Self {
            guild_id: &settings.guild_id,
            report_interval_days: settings.report_interval_days,
            reminder_days_before: settings.reminder_days_before,
            min_test_days: settings.min_test_days,
            show_vocal_activity: settings.show_vocal_activity,
            show_absences: settings.show_absences,
            created_at: IsoDate(settings.created_at),
            updated_at: IsoDate(settings.updated_at),
        }
    }
}

#[derive(Serialize)]
struct SettingsAnswer<'a> {
    config: ShownSettings<'a>,
}

/// `GET /tutoring/config`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let settings = of_server(db, &data_id).await?;
    let config = (&settings).into();
    Ok(Json(SettingsAnswer { config }).into_response())
}

/// `PATCH /tutoring/config`: only what is sent changes. A switch that isn't
/// true or false is left as it is.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Managing).await?;

    let mut changes = ActiveModel {
        ..Default::default()
    };
    let mut changed: Vec<String> = Vec::new();
    for (name, write) in &LENGTHS {
        let Some(value) = sent.get(*name) else {
            continue;
        };
        let Some(days) = days(name, value) else {
            let why = t("api.tutoring_days_invalid");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        };
        write(&mut changes, days);
        changed.push(format!("{name}: {days}"));
    }
    for (name, write) in &SWITCHES {
        if let Some(on) = sent.get(*name).and_then(Value::as_bool) {
            write(&mut changes, on);
            changed.push(format!("{name}: {on}"));
        }
    }

    let mut settings = of_server(db, &data_id).await?;
    if !changed.is_empty() {
        changes.updated_at = Set(now());
        let saved = Entity::update_many()
            .set(changes)
            .filter(Column::GuildId.eq(data_id.as_str()))
            .exec_with_returning(db)
            .await?;
        if let Some(saved) = saved.into_iter().next() {
            settings = saved;
        }
    }

    note(db, &member, "Réglages du tutorat", &changed.join(", ")).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let config = (&settings).into();
    Ok(Json(SettingsAnswer { config }).into_response())
}
