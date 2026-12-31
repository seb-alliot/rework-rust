//! The other bots of the server.
use super::{
    modules,
    permissions::MOST_MEMBERS,
    reading::Read,
    report::{Category, Entity, Report, Severity, listed},
};
use base_discord::{
    rights::permissions::{ADMINISTRATOR, MANAGE_GUILD, MANAGE_ROLES, MANAGE_WEBHOOKS},
    server_content::server::Member,
};

const BOTS: Category = Category::Bots;

pub fn check(read: &Read, report: &mut Report) {
    let server = &read.server;
    // This one doesn't judge itself.
    let others = || {
        read.members
            .iter()
            .filter(move |member| member.user.bot && member.id() != read.bot_id)
    };
    let is_admin = |bot: &Member| server.grants(bot, ADMINISTRATOR);

    let admins: Vec<&Member> = others().filter(|bot| is_admin(bot)).collect();
    let id = "bots.admin_bots";
    if admins.is_empty() {
        let detail = report.say("admin_bots_ok_detail");
        report.approve(BOTS, id, report.say("admin_bots_ok_title"), detail);
    } else {
        flag(report, id, (Severity::Critical, 12), "admin_bots", &admins);
    }

    let privileged: Vec<&Member> = others()
        .filter(|bot| {
            !is_admin(bot) && server.grants(bot, MANAGE_GUILD | MANAGE_WEBHOOKS | MANAGE_ROLES)
        })
        .collect();
    if !privileged.is_empty() {
        flag(
            report,
            "bots.privileged_bots",
            (Severity::Warning, 5),
            "privileged_bots",
            &privileged,
        );
    }

    let count = count(read);
    if count > 15 {
        report.flag(
            (BOTS, "bots.count"),
            Severity::Info,
            3,
            "bot_count",
            &[("count", &count.to_string())],
        );
    }

    let id = "bots.antibot_disabled";
    if read.auto_mod.as_ref().is_some_and(|on| on.anti_bot_enabled) {
        let detail = report.say("antibot_ok_detail");
        report.approve(BOTS, id, report.say("antibot_ok_title"), detail);
    } else {
        let fix = modules::turn_on(
            report,
            "enable_automod_module",
            "antiBotEnabled",
            "antibot_fix",
        );
        report
            .flag((BOTS, id), Severity::Warning, 6, "antibot", &[])
            .fix = Some(fix);
    }
}

/// All the bots, this one included.
pub fn count(read: &Read) -> usize {
    read.members.iter().filter(|member| member.user.bot).count()
}

fn flag(
    report: &mut Report,
    id: &'static str,
    (severity, weight): (Severity, i64),
    texts: &str,
    bots: &[&Member],
) {
    let names = bots.iter().map(|bot| bot.user.username.as_str());
    report
        .flag(
            (BOTS, id),
            severity,
            weight,
            texts,
            &[
                ("count", &bots.len().to_string()),
                ("names", &listed(names, MOST_MEMBERS)),
            ],
        )
        .entities = Some(
        bots.iter()
            .map(|bot| Entity::new("bot", bot.id(), &bot.user.username))
            .collect(),
    );
}
