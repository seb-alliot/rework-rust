//! What the page of the rules writes besides its articles
//! (`moderation::RegulationArticle`): `/dashboard/{guild_id}/regulation`.
mod captcha_settings;
mod identity_check;
mod page_parts;

pub use captcha_settings::CaptchaSettings;
pub use identity_check::IdentityCheck;
pub use page_parts::{AcceptanceRole, ArticlesOrder, RegulationChannel};
