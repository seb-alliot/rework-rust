//! The staff told of an account too recent, and of what was done with it.
// Bot: accountAgeGuardService.ts, `sendAccountAgeAlert`.
use super::{Action, Case, minimum::days};
use crate::emergency::raid_alert::{RED, post_to_staff};
use base_database::db::now;
use base_discord::requests::messages::{Embed, Message};
use base_writing::format::iso_date;

const YELLOW: u32 = 0xfe_e7_5c;

impl Action {
    fn said(self, case: &Case<'_>) -> String {
        let key = match self {
            Self::Alert => "action_alert",
            Self::Kick => "action_kick",
            Self::Ban => "action_ban",
            Self::Jail => "action_jail",
            Self::BanUntil => "action_tempban",
        };
        case.say(key, &[])
    }
}

/// `wanted` is told too when something else was done.
pub(super) async fn post(case: &Case<'_>, wanted: Action, done: Action) {
    let channel_id = case.settings.account_age_alert_channel_id.as_deref();
    let Some(channel_id) = channel_id.filter(|id| !id.is_empty()) else {
        return;
    };
    let message = Message::embed(described(case, wanted, done));
    post_to_staff(&case.settings.guild_id, channel_id, &message).await;
}

fn described(case: &Case<'_>, wanted: Action, done: Action) -> Embed {
    let user_id = case.member.id();
    let tag = case.member.user.tag();
    let about = [
        ("user", user_id),
        ("tag", tag.as_str()),
        ("threshold", case.threshold.as_str()),
    ];
    let created = format!(
        "<t:{}:R> ({})",
        case.created_at.and_utc().timestamp(),
        age(case)
    );
    let mut fields = vec![
        (case.say("field_created", &[]), created, true),
        (case.say("field_action", &[]), done.said(case), true),
    ];
    if wanted != done {
        let wanted = wanted.said(case);
        fields.push((
            case.say("field_warning", &[]),
            case.say("not_applied", &[("action", &wanted)]),
            false,
        ));
    }
    Embed {
        title: case.say("alert_title", &[]),
        description: Some(case.say("alert_desc", &about)),
        color: if done == Action::Alert { YELLOW } else { RED },
        fields,
        footer: Some(case.say("footer_id", &[("id", user_id)])),
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

/// In hours the first day, then in days.
fn age(case: &Case<'_>) -> String {
    let age = now() - case.created_at;
    if age.num_hours() < 24 {
        return format!("{} h", Ord::max(age.num_hours(), 0));
    }
    days(age.num_days(), case.lang)
}
