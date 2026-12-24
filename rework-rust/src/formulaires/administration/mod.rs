//! What the administrators of Kotbo write: `/admin/security`, `/admin/billing`,
//! `/admin/whitelabel`, `/admin/feedback`, `/admin/achievements`.
mod access_extension;
mod achievement_grant;
mod activation_code;
mod banned_instance;
mod brand_server;
mod broadcast_picture;
mod broadcast_template;
mod feature_page_changes;
mod feedback_reply;
mod global_admin;
mod global_ban;
mod global_word;
mod hidden_template;
mod instance_changes;
mod new_feature_page;
mod new_instance;
mod plan_gift;
mod report_decision;
mod server_access;
mod server_plan;
mod subscription_move;
mod suspended_site;
mod website_page;
mod wrapped_lock;

use runique::{prelude::*, translation::t};

pub use access_extension::AccessExtension;
pub use achievement_grant::AchievementGrant;
pub use activation_code::ActivationCode;
pub use banned_instance::BannedInstance;
pub use brand_server::BrandServer;
pub use broadcast_picture::BroadcastPicture;
pub use broadcast_template::BroadcastTemplate;
pub use feature_page_changes::FeaturePageChanges;
pub use feedback_reply::FeedbackReply;
pub use global_admin::GlobalAdmin;
pub use global_ban::GlobalBan;
pub use global_word::GlobalWord;
pub use hidden_template::HiddenTemplate;
pub use instance_changes::InstanceChanges;
pub use new_feature_page::NewFeaturePage;
pub use new_instance::NewInstance;
pub use plan_gift::PlanGift;
pub use report_decision::ReportDecision;
pub use server_plan::ServerPlan;
pub use subscription_move::SubscriptionMove;
pub use suspended_site::SuspendedSite;
pub use wrapped_lock::WrappedLock;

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
