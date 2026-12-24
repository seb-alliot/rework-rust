//! The cards of settings of each tab, saved together by the form of the tab.
mod captcha;
mod raid_detection;
mod scams_and_invites;
mod vision_and_jail;

use pages_core::dashboard::shared::forms::form_choices::Choice;

pub use captcha::captcha;
pub use raid_detection::detection;
pub use scams_and_invites::{invites, scams};
pub use vision_and_jail::{VISION_SANCTIONS, durations, jail, vision};

/// The channels and roles the fields offer.
pub struct Places<'a> {
    pub channels: &'a [Choice],
    pub voice_channels: &'a [Choice],
    pub roles: &'a [Choice],
}
