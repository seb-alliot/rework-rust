//! Whom a message notifies: nobody, unless it says so.
use runique::prelude::Serialize;

#[derive(Clone, Default)]
pub enum Mentions {
    /// The names written in it are shown, and nobody is notified.
    #[default]
    Closed,
    /// These members and these roles only.
    Only {
        users: Vec<String>,
        roles: Vec<String>,
    },
    /// The members it names, not the roles nor everyone.
    Members,
    /// The roles and everyone it names, not the members.
    AllButMembers,
    /// Everyone it names, as Discord does by itself: for a text the server's
    /// staff wrote knowing it.
    AsWritten,
}

/// As Discord takes them.
#[derive(Serialize)]
pub(super) struct Allowed<'a> {
    parse: &'static [&'static str],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    users: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    roles: &'a [String],
    /// Whether the author of the message answered to is notified.
    #[serde(skip_serializing_if = "Option::is_none")]
    replied_user: Option<bool>,
}

impl Mentions {
    pub fn of_member(user_id: &str) -> Self {
        Self::Only {
            users: vec![user_id.to_owned()],
            roles: Vec::new(),
        }
    }

    pub fn of_role(role_id: &str) -> Self {
        Self::Only {
            users: Vec::new(),
            roles: vec![role_id.to_owned()],
        }
    }

    pub(super) fn allowed(&self) -> Allowed<'_> {
        let (parse, users, roles): (&'static [&'static str], &[String], &[String]) = match self {
            Self::Closed => (&[], &[], &[]),
            Self::Only { users, roles } => (&[], users, roles),
            Self::Members => (&["users"], &[], &[]),
            Self::AllButMembers => (&["roles", "everyone"], &[], &[]),
            Self::AsWritten => (&["users", "roles", "everyone"], &[], &[]),
        };
        Allowed {
            parse,
            users,
            roles,
            replied_user: matches!(self, Self::AsWritten).then_some(true),
        }
    }
}
