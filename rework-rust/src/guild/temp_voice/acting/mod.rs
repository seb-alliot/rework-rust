//! Who may do what in a channel, with the reason why not: a button that is no use is greyed
//! and says so.
mod member;
mod staff_rights;

use base_discord::rights::permissions::{ADMINISTRATOR, include};
use base_writing::bot_texts::said;
use runique::translation::Lang;

pub use self::{
    member::{MemberAction, Target, may_act_on},
    staff_rights::{StaffRight, StaffRights},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Owner,
    /// Of the staff of the server. Whoever only passes by is stopped before.
    Moderator,
    Admin,
}

/// Who clicks.
pub struct Acting<'a> {
    pub id: &'a str,
    pub permissions: u128,
}

impl Role {
    /// `None` for someone Discord no longer knows on the server.
    pub fn of(acting: Option<&Acting<'_>>, owner_id: &str, server_owner_id: &str) -> Self {
        match acting {
            Some(acting) if acting.id == owner_id => Self::Owner,
            Some(acting)
                if include(acting.permissions, ADMINISTRATOR) || acting.id == server_owner_id =>
            {
                Self::Admin
            }
            _ => Self::Moderator,
        }
    }
}

/// What the panel offers to do to the channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Rename,
    /// The status Discord shows under the name.
    ChangeStatus,
    Limit,
    Lock,
    ChangeWriteMode,
    Reserve,
    /// Take over a channel without an owner.
    Claim,
    AskAccess,
    /// To one of its members.
    To(MemberAction),
}

impl Action {
    /// The right of the staff it needs; without one, the staff always may.
    const fn right(self) -> Option<StaffRight> {
        match self {
            // The status is a free text on the channel too.
            Self::Rename | Self::ChangeStatus => Some(StaffRight::Rename),
            Self::Limit => Some(StaffRight::Limit),
            Self::Lock => Some(StaffRight::Lock),
            Self::ChangeWriteMode => Some(StaffRight::ChangeWriteMode),
            Self::Reserve => Some(StaffRight::Reserve),
            Self::To(MemberAction::Kick | MemberAction::Ban) => Some(StaffRight::KickOrBan),
            Self::To(MemberAction::Transfer) => Some(StaffRight::Transfer),
            Self::Claim | Self::AskAccess | Self::To(MemberAction::Trust) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    AdminsOnly,
    AlreadyOwner,
    TargetIsStaff,
    TargetIsOutside,
    TargetIsOneself,
    TargetIsOwner,
}

#[derive(Debug)]
pub struct Refusal {
    pub why: Why,
    /// In the language of the server, without an emoji.
    pub said: String,
}

impl Refusal {
    pub(crate) fn new(why: Why, said: String) -> Self {
        Self { why, said }
    }
}

/// What the role allows. The rights are those of the staff: they limit neither the owner
/// at home nor an administrator.
pub fn may_act(
    role: Role,
    action: Action,
    rights: &StaffRights,
    lang: Lang,
) -> Result<(), Refusal> {
    match (role, action) {
        (Role::Owner, Action::Claim) => Err(Refusal::new(
            Why::AlreadyOwner,
            said(lang, "panel_tempvoice_refuse_already_owner"),
        )),
        (Role::Owner, Action::AskAccess) => Err(Refusal::new(
            Why::AlreadyOwner,
            said(lang, "panel_tempvoice_refuse_already_home"),
        )),
        (Role::Owner | Role::Admin, _) => Ok(()),
        (Role::Moderator, _) => match action.right() {
            Some(right) if rights.are_for_admins(right) => {
                Err(Refusal::new(Why::AdminsOnly, right.for_admins_only(lang)))
            }
            _ => Ok(()),
        },
    }
}
