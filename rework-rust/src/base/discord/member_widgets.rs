//! The widget members can show on their Discord profile.
use runique::prelude::{Serialize, serde_json::Value};

use crate::{
    DiscordError, Refusal,
    requests::{Kind, api::change_widget, checked_id},
};
use base_settings::SETTINGS;

/// The first member linked got this identity, the others their own identifier.
const FIRST_IDENTITY: &str = "0";

#[derive(Serialize)]
pub struct Widget {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    pub data: Fields,
}

#[derive(Default, Serialize)]
pub struct Fields {
    pub dynamic: Vec<Field>,
}

/// A part of the widget, by the name its design knows it under.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Field {
    Text {
        #[serde(rename = "type")]
        kind: Kind<1>,
        name: &'static str,
        value: String,
    },
    Picture {
        #[serde(rename = "type")]
        kind: Kind<3>,
        name: &'static str,
        value: Picture,
    },
}

#[derive(Serialize)]
pub struct Picture {
    url: String,
}

impl Field {
    pub fn text(name: &'static str, value: impl Into<String>) -> Self {
        Self::Text {
            kind: Kind,
            name,
            value: value.into(),
        }
    }

    pub fn picture(name: &'static str, url: impl Into<String>) -> Self {
        Self::Picture {
            kind: Kind,
            name,
            value: Picture { url: url.into() },
        }
    }
}

/// Why the widget of a member wasn't written.
#[derive(Debug)]
pub enum WidgetRefusal {
    /// The member hasn't let the application write it, or doesn't anymore.
    NotAuthorized,
    /// Another account has the identity already.
    IdentityTaken,
    /// The identity isn't the one the account was linked with.
    OtherIdentity,
    /// The account was never linked.
    NotLinked,
    Other(Refusal),
}

impl From<DiscordError> for WidgetRefusal {
    fn from(error: DiscordError) -> Self {
        Self::Other(error.into())
    }
}

impl From<Refusal> for WidgetRefusal {
    fn from(refusal: Refusal) -> Self {
        if is_other_identity(&refusal) {
            return Self::OtherIdentity;
        }
        let is_gone = matches!(refusal.error, DiscordError::Refused(404));
        match refusal.code {
            Some(50026) => Self::NotAuthorized,
            Some(40106) => Self::IdentityTaken,
            Some(10069) => Self::NotLinked,
            _ if is_gone => Self::NotLinked,
            _ => Self::Other(refusal),
        }
    }
}

fn is_other_identity(refusal: &Refusal) -> bool {
    const MISMATCH: &str = "APPLICATION_IDENTITY_PROVIDER_USER_ID_MISMATCH";

    let reasons = refusal
        .details
        .as_ref()
        .and_then(|details| details.pointer("/provider_issued_user_id/_errors"))
        .and_then(Value::as_array);
    let mut reasons = reasons.into_iter().flatten();
    reasons.any(|reason| reason.get("code").and_then(Value::as_str) == Some(MISMATCH))
}

/// Writes the widget of the member.
pub async fn write(user_id: &str, widget: &Widget) -> Result<(), WidgetRefusal> {
    const WANTS_ANOTHER: u32 = 40113;

    match write_as(user_id, user_id, widget).await {
        Err(refusal) if refusal.code == Some(WANTS_ANOTHER) || is_other_identity(&refusal) => {
            Ok(write_as(user_id, FIRST_IDENTITY, widget).await?)
        }
        written => Ok(written?),
    }
}

/// Empties the widget of the member; there is nothing to do for one who has
/// none.
pub async fn clear(user_id: &str) -> Result<(), Refusal> {
    let nothing = Widget {
        username: None,
        data: Fields::default(),
    };
    match write(user_id, &nothing).await {
        Err(WidgetRefusal::Other(refusal)) => Err(refusal),
        _ => Ok(()),
    }
}

async fn write_as(user_id: &str, identity: &str, widget: &Widget) -> Result<(), Refusal> {
    let path = format!(
        "/applications/{}/users/{}/identities/{identity}/profile",
        checked_id(&SETTINGS.discord_client_id)?,
        checked_id(user_id)?
    );
    change_widget(&path, widget).await
}
