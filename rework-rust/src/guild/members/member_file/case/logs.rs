//! What the journal says of the member.
use runique::sea_orm::Condition;
use runique::{
    prelude::*,
    regex::{RegexBuilder, escape},
    utils::aliases::ADb,
};

use base_writing::format::IsoDate;
use entities_settings::dashboard_audit_log::{Column, Entity, Model};

const READ: u64 = 500;
const SHOWN: usize = 120;

/// The entries that name the member, the latest first.
pub(super) async fn read(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<Model>, DbErr> {
    let names_them = Condition::any()
        .add(Column::User.contains(user_id))
        .add(Column::Details.contains(user_id));
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(names_them)
        .order_by_desc(Column::DateIso)
        .limit(READ)
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownLog<'a> {
    id: &'a str,
    user: &'a str,
    action: &'a str,
    context: &'a str,
    module: &'a str,
    event_type: &'a str,
    source: &'static str,
    details: &'a str,
    date_iso: IsoDate,
    channel_id: Option<&'a str>,
}

pub(super) fn shown(logs: &[Model]) -> Vec<ShownLog<'_>> {
    let latest = logs.iter().take(SHOWN);
    latest
        .map(|log| ShownLog {
            id: &log.id,
            user: &log.user,
            action: &log.action,
            context: &log.context,
            module: &log.module,
            event_type: &log.event_type,
            source: if log.event_type == "Discord" {
                "discord"
            } else {
                "dashboard"
            },
            details: &log.details,
            date_iso: IsoDate(log.date_iso),
            channel_id: log.channel_id.as_deref(),
        })
        .collect()
}

/// The invitation written in the entry of an arrival.
#[derive(Default)]
pub(super) struct Written {
    pub code: Option<String>,
    pub inviter_id: Option<String>,
    pub inviter_tag: Option<String>,
}

/// The one of the latest shown entry that has one.
pub(super) fn invitation_in(logs: &[Model]) -> Option<Written> {
    static CODES: LazyLock<[Regex; 2]> =
        LazyLock::new(|| ["Invite utilisée", "Invite d'arrivée"].map(field));
    static INVITER: LazyLock<Regex> = LazyLock::new(|| field("Créateur de l'invite"));
    static INVITER_ID: LazyLock<Regex> = LazyLock::new(|| field("ID créateur"));
    static MENTION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<@!?([0-9]+)>").expect("a valid pattern"));
    static LAST_MENTION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s*\(<@!?[0-9]+>\)\s*$").expect("a valid pattern"));

    let read = |field: &Regex, details: &str| {
        let value = field.captures(details)?[1].trim().to_string();
        Some(value).filter(|value| !value.is_empty())
    };
    logs.iter().take(SHOWN).find_map(|log| {
        let details = log.details.as_str();
        let code = CODES.iter().find_map(|code| read(code, details));
        let inviter = read(&INVITER, details);
        let inviter_id = read(&INVITER_ID, details);
        if code.is_none() && inviter.is_none() && inviter_id.is_none() {
            return None;
        }
        let mentioned = || {
            let mention = MENTION.captures(inviter.as_deref()?)?;
            Some(mention[1].to_string())
        };
        let tag = inviter.as_deref().map(|inviter| {
            let tag = LAST_MENTION.replace(inviter, "");
            tag.trim().to_string()
        });
        Some(Written {
            code,
            inviter_id: inviter_id.or_else(mentioned),
            inviter_tag: tag.filter(|tag| !tag.is_empty()),
        })
    })
}

/// What follows `label:` on its line, up to a bar.
fn field(label: &str) -> Regex {
    RegexBuilder::new(&format!(r"{}:\s*([^\n|]+)", escape(label)))
        .case_insensitive(true)
        .build()
        .expect("a valid pattern")
}
