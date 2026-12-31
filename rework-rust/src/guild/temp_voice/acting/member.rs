//! What may be done to a member. It depends on who they are as much as on who clicks.
use runique::translation::Lang;

use super::{Action, Refusal, Role, StaffRights, Why, may_act};

use base_writing::bot_texts::{said, said_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberAction {
    Kick,
    Ban,
    /// Or no longer: a single button, whose text says which.
    Trust,
    /// Give them the channel.
    Transfer,
}

/// The member it is done to.
pub struct Target {
    /// `None` for who can't be named.
    pub name: Option<String>,
    pub is_staff: bool,
    pub is_owner: bool,
    /// Whether they are who clicks.
    pub is_oneself: bool,
    pub is_in_channel: bool,
    pub is_trusted: bool,
}

impl Target {
    /// The sentence `name` about them, or the one for who has no name.
    fn named(&self, lang: Lang, name: &str) -> String {
        match &self.name {
            Some(shown) => said_with(lang, &format!("{name}_named"), &[("name", shown)]),
            None => said(lang, name),
        }
    }

    /// The sentence `name`, which starts with who they are.
    fn about(&self, lang: Lang, name: &str) -> String {
        let nobody = || said(lang, "panel_tempvoice_target_this_person");
        let who = self.name.clone().unwrap_or_else(nobody);
        said_with(lang, name, &[("who", &who)])
    }
}

impl MemberAction {
    pub fn label(self, target: &Target, lang: Lang) -> String {
        let action = match self {
            Self::Kick => "kick",
            Self::Ban => "ban",
            Self::Trust if target.is_trusted => "untrust",
            Self::Trust => "trust",
            Self::Transfer => "transfer",
        };
        said(lang, &format!("panel_tempvoice_action_{action}"))
    }

    fn check(self, target: &Target, lang: Lang) -> Result<(), Refusal> {
        let refused = |why, said| Err(Refusal::new(why, said));
        match self {
            Self::Kick | Self::Ban if target.is_oneself => {
                let sentence = if self == Self::Kick {
                    "panel_tempvoice_refuse_kick_self"
                } else {
                    "panel_tempvoice_refuse_ban_self"
                };
                refused(Why::TargetIsOneself, said(lang, sentence))
            }
            Self::Kick | Self::Ban if target.is_staff => refused(
                Why::TargetIsStaff,
                target.named(lang, "panel_tempvoice_refuse_target_staff"),
            ),
            // Someone who isn't there may be banned: they no longer see the channel.
            Self::Kick if !target.is_in_channel => refused(
                Why::TargetIsOutside,
                target.about(lang, "panel_tempvoice_refuse_target_outside"),
            ),
            // Their access is that of the owner: taking it back would remove the rule that
            // holds all their rights.
            Self::Trust if target.is_owner => refused(
                Why::TargetIsOwner,
                target.named(lang, "panel_tempvoice_refuse_target_is_owner"),
            ),
            Self::Transfer if target.is_oneself => refused(
                Why::TargetIsOneself,
                said(lang, "panel_tempvoice_refuse_transfer_self"),
            ),
            Self::Transfer if target.is_owner => refused(
                Why::TargetIsOwner,
                target.about(lang, "panel_tempvoice_refuse_transfer_already_owner"),
            ),
            _ => Ok(()),
        }
    }
}

/// What the role allows, then what the member does.
pub fn may_act_on(
    role: Role,
    action: MemberAction,
    rights: &StaffRights,
    target: &Target,
    lang: Lang,
) -> Result<(), Refusal> {
    may_act(role, Action::To(action), rights, lang)?;
    action.check(target, lang)
}
