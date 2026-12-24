//! The journal in plain words: its actions are stored as `domain.verb`, which
//! nobody has to read (`lib/components/admin/auditLabels.ts`).
use pages_core::dashboard::shared::writing::translated_texts::text;

/// What an action is about, before its first dot.
const DOMAINS: [&str; 19] = [
    "broadcast",
    "guild",
    "shard",
    "admin",
    "blacklist",
    "whitelabel",
    "gdpr",
    "site",
    "banned_word",
    "activation_code",
    "achievement",
    "feature_page",
    "instance",
    "maintenance",
    "errors",
    "query_stats",
    "staff_server",
    "dashboard",
    "message",
];

/// The actions that have a text of their own.
const ACTIONS: [&str; 62] = [
    "site.report_status",
    "site.suspend",
    "site.unsuspend",
    "dashboard.global_admin_write",
    "message.search",
    "query_stats.reset",
    "shard.restart_all",
    "shard.restart",
    "guild.invite",
    "guild.leave",
    "admin.grant",
    "admin.revoke",
    "blacklist.add",
    "blacklist.remove",
    "banned_word.upsert",
    "banned_word.cleanup",
    "banned_word.update",
    "banned_word.delete",
    "support_server.update",
    "maintenance.enable",
    "maintenance.disable",
    "errors.purge",
    "broadcast.media.upload",
    "broadcast.media.delete",
    "broadcast.cancel",
    "broadcast.schedule",
    "broadcast.send",
    "guild.plan.set",
    "guild.billing.gift",
    "guild.billing.detach",
    "guild.billing.trial_reset",
    "guild.billing.transfer",
    "guild.billing.resync",
    "activation_code.create",
    "activation_code.revoke",
    "staff_server.reconcile",
    "guild.deactivate",
    "guild.activate",
    "guild.access_extend",
    "guild.rescan_stats",
    "guild.resync_all",
    "guild.reset_template",
    "guild.onboarding.skip",
    "guild.rescan_members",
    "whitelabel.create",
    "whitelabel.update",
    "whitelabel.delete",
    "whitelabel.bind_guild",
    "whitelabel.unbind_guild",
    "instance.ban",
    "instance.unban",
    "instance.authorize",
    "instance.revoke",
    "gdpr.delete_reviews",
    "gdpr.preview",
    "gdpr.export",
    "achievement.grant",
    "achievement.revoke",
    "feature_page.create",
    "feature_page.import",
    "feature_page.update",
    "feature_page.delete",
];

/// What an action was done to.
const TARGETS: [&str; 7] = [
    "guild",
    "user",
    "shard",
    "container",
    "broadcast",
    "broadcast_media",
    "banned_word",
];

/// `domain.verb` in words: that of the table when it is there, else its own.
fn code_in_words(code: &str, known: &[&str], prefix: &str) -> String {
    if known.contains(&code) {
        return text(&format!("{prefix}{}", code.replace('.', "_")));
    }
    let words = code.replace(['.', '_'], " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

pub fn domain_of(action: &str) -> &str {
    action.split('.').next().unwrap_or(action)
}

pub fn domain(action: &str) -> String {
    code_in_words(domain_of(action), &DOMAINS, "cns_aud_domain_")
}

pub fn action(action: &str) -> String {
    code_in_words(action, &ACTIONS, "cns_aud_did_")
}

pub fn target(kind: &str) -> String {
    code_in_words(kind, &TARGETS, "cns_aud_on_")
}
