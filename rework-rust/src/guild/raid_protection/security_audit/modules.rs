//! Which of the bot's own protections are on, and where it tells of them.
use super::{
    protections::{RAID, at_the_door, once_inside},
    reading::Read,
    report::{Category, Entity, Fix, Payload, Report, Severity},
};
use base_discord::rights::permissions::SEND_MESSAGES;

const MODULES: Category = Category::Modules;

/// Turns on the setting `field`.
pub fn turn_on(report: &Report, action: &'static str, field: &'static str, label: &str) -> Fix {
    Fix {
        action,
        label: report.say(label),
        payload: Some(Payload::Field { field }),
        risky: None,
    }
}

pub fn guard_invites(report: &Report) -> Fix {
    turn_on(report, RAID, "inviteGuardEnabled", "fix_invite_guard")
}

pub fn check(read: &Read, report: &mut Report) {
    for module in at_the_door(read).into_iter().chain(once_inside(read)) {
        let (action, field, label) = module.fix;
        if module.is_on {
            let title = report.say(&format!("{}_title", module.texts));
            let values: Vec<(&str, &str)> = module
                .values
                .iter()
                .map(|(key, value)| (*key, value.as_str()))
                .collect();
            let detail = report.say_with(&format!("{}_ok", module.texts), &values);
            report.approve(MODULES, module.id, title_when_on(&title), detail);
        } else {
            let fix = turn_on(report, action, field, label);
            report
                .flag(
                    (MODULES, module.id),
                    module.severity,
                    module.weight,
                    module.texts,
                    &[],
                )
                .fix = Some(fix);
        }
    }
    check_logs(read, report);

    let has_silent_alerts = read.protection.as_ref().is_some_and(|protection| {
        protection.anti_raid_enabled && is_blank(&protection.anti_raid_alert_channel_id)
    });
    if has_silent_alerts {
        let id = "modules.raid_alert_channel";
        report.flag((MODULES, id), Severity::Warning, 5, "raid_alert", &[]);
    }
}

fn is_blank(id: &Option<String>) -> bool {
    id.as_deref().is_none_or(str::is_empty)
}

/// The titles say what is wrong: « Anti-raid désactivé » becomes « Anti-raid ».
fn title_when_on(title: &str) -> String {
    let title = [" désactivée", " désactivé", " disabled"]
        .into_iter()
        .find_map(|end| title.strip_suffix(end))
        .unwrap_or(title);
    if let Some(rest) = title.strip_prefix("Aucun") {
        format!("Filtre{rest}")
    } else if let Some(rest) = title.strip_prefix("No w") {
        format!("W{rest}")
    } else {
        title.to_owned()
    }
}

/// The channel where the bot tells what it does: without it, nobody sees the
/// rest.
fn check_logs(read: &Read, report: &mut Report) {
    let id = "modules.log_channel";
    let settings = read.settings.as_ref();
    let channel_id = settings
        .and_then(|settings| settings.log_channel_id.as_deref())
        .filter(|channel_id| !channel_id.is_empty());
    let Some(channel_id) = channel_id else {
        report.flag((MODULES, id), Severity::Critical, 8, "logs_none", &[]);
        return;
    };
    let values = [("channelId", channel_id)];
    let Some(channel) = read.server.channel(channel_id) else {
        report.flag(
            (MODULES, id),
            Severity::Critical,
            8,
            "logs_missing",
            &values,
        );
        return;
    };
    let is_mute = read
        .bot()
        .is_some_and(|bot| !read.server.allows(channel_id, bot, SEND_MESSAGES));
    if is_mute {
        report
            .flag((MODULES, id), Severity::Critical, 8, "logs_perm", &values)
            .entities = Some(vec![Entity::new("channel", &channel.id, &channel.name)]);
    } else {
        let detail = report.say_with("logs_ok_detail", &[("channel", &channel.name)]);
        report.approve(MODULES, id, report.say("logs_ok_title"), detail);
    }
}
