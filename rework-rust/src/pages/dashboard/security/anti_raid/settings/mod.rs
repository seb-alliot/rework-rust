//! The cards of settings of each tab, saved together by the form of the tab, and
//! those that have a form of their own.
mod captcha;
mod invitation;
mod raid_detection;
mod reports;
mod scams_and_invites;
mod transparency;
mod vision_and_jail;

use tools::forms::form_choices::Choice;

pub use captcha::captcha;
pub use invitation::invitation;
pub use raid_detection::detection;
pub use scams_and_invites::{invites, scams};
pub use transparency::transparency;
pub use vision_and_jail::{VISION_SANCTIONS, cleanup, durations, jail, vision};

/// The channels and roles the fields offer.
pub struct Places<'a> {
    pub channels: &'a [Choice],
    pub voice_channels: &'a [Choice],
    pub roles: &'a [Choice],
}
