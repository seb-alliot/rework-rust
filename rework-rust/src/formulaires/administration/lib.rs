//! What the administrators of Kotbo write: `/admin/security`, `/admin/billing`,
//! `/admin/whitelabel`, `/admin/feedback`, `/admin/achievements`,
//! `/admin/analytics/alerts`, `/admin/config`, `/admin/shards`.
mod alert_limits;
mod bot_settings;
mod communication;
mod moderation;
mod servers;
mod support_server;

use runique::{prelude::*, translation::t};

pub use alert_limits::AlertLimits;
pub use bot_settings::{BotStatusSettings, ShardSettings};
pub use communication::{
    AchievementGrant, Announcement, BroadcastChannel, BroadcastPicture, BroadcastSource,
    BroadcastTemplate, FeaturePageChanges, FeedbackReply, FeedbackStatus, FeedbackStatuses,
    NewFeaturePage, WebsitePageContent,
};
pub use moderation::{
    GlobalAdmin, GlobalBan, GlobalWord, HiddenTemplate, ImportedWords, ReportDecision,
    SuspendedSite,
};
pub use servers::{
    AccessExtension, ActivationCode, BannedInstance, BrandServer, InstanceChanges, NewInstance,
    PlanGift, ServerPlan, SubscriptionMove, WrappedAnnouncement, WrappedLock,
};
pub use support_server::SupportServer;

/// The key of an account in the tables of `/admin/security`: `#[form]` takes no
/// primary key.
const ACCOUNT: &str = "userId";

/// The Discord ID of an account, which may not exist: the route then asks
/// Discord. `security.js` reads it by its name.
fn add_account(form: &mut Forms, what: &str, placeholder: &str) {
    let mut account = TextField::text(ACCOUNT).placeholder(&t(placeholder));
    account.set_required(true, Some(&t("api.discord_id_required")));
    form.field(&account);
    show_as_id(form, ACCOUNT);
    form.field_attr(ACCOUNT, "autocomplete", "off")
        .field_attr(ACCOUNT, "aria-label", &t(what));
}

/// Digits, drawn as code.
fn show_as_id(form: &mut Forms, name: &str) {
    form.field_attr(name, "class", "is-code")
        .field_attr(name, "inputmode", "numeric");
}
