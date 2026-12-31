//! What the dashboard asks about the channels that are open
//! (`PATCH …/temp-voice/channels/:channelId` of `channels-management.ts`): only this
//! process remembers them, and may change them each in its turn.
//!
//! The answer has the `status` and the `message` of the TypeScript route; a refusal has
//! its `code` too.
mod changes;
mod outcome;

use runique::prelude::{ActiveModelTrait, Set, serde_json::Value, tracing};

use base_discord::{
    DiscordError,
    server_content::server::{Role, kind},
};
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};
use entities_settings::dashboard_audit_log::ActiveModel;
use guild_temp_voice::open::{self, TempChannel};

use self::outcome::{NOT_FOUND, NOT_TEMPORARY, Stopped, answered};
use crate::{
    around::Around,
    channel::OnDiscord,
    life::{of_discord, taking_up},
    panel::refresh,
};

/// The TypeScript bot and the page of the channels ask by these names.
pub const REQUESTS: &[Requested] = &[
    Requested {
        name: "temp_voice_close",
        run: |request| Box::pin(async move { answered(changes::close(request).await) }),
    },
    Requested {
        name: "temp_voice_rename",
        run: |request| Box::pin(async move { answered(changes::rename(request).await) }),
    },
    Requested {
        name: "temp_voice_reserve",
        run: |request| Box::pin(async move { answered(changes::reserve(request).await) }),
    },
    Requested {
        name: "temp_voice_redraw",
        run: |request| Box::pin(redraw(request)),
    },
];

/// The panels of the server look different: its language changed, say. Nobody waits for the
/// answer.
async fn redraw(request: &Request) -> Result<Value, Failed> {
    make_sure(request).await?;
    refresh::all_of(&request.engine, &request.guild_id);
    Ok(Value::Null)
}

async fn make_sure(request: &Request) -> Result<(), Failed> {
    if taking_up::make_sure(&request.engine, &request.guild_id).await {
        return Ok(());
    }
    Err(Failed::Undelivered("vocaux temporaires pas encore repris"))
}

/// A change asked for a channel.
struct Asked<'a> {
    around: Around,
    channel_id: &'a str,
    /// Who asks, as the audit log of the server names them.
    user: &'a str,
    user_id: &'a str,
}

impl<'a> Asked<'a> {
    async fn read(request: &'a Request) -> Result<Self, Failed> {
        make_sure(request).await?;
        let around = Around::read(&request.engine, &request.guild_id).await;
        let around = around.map_err(of_discord)?;
        let text = |name: &str| request.body[name].as_str().unwrap_or_default();
        Ok(Self {
            around: around.ok_or(Failed::Undelivered("serveur sans réglages, ou quitté"))?,
            channel_id: text("channelId"),
            user: text("user"),
            user_id: text("userId"),
        })
    }

    /// The channel as it is remembered, once its turn has come.
    fn open(&self) -> Result<TempChannel, Stopped> {
        let open = open::read(self.channel_id);
        if let Some(open) = open.filter(|open| open.guild_id == self.around.guild_id) {
            return Ok(open);
        }
        let channel = self.around.server().channel(self.channel_id);
        let is_voice = channel.is_some_and(|channel| channel.kind == kind::VOICE);
        Err(if is_voice { NOT_TEMPORARY } else { NOT_FOUND }.into())
    }

    /// The channel with its category, to write on it.
    async fn channel(&self) -> Result<OnDiscord, Stopped> {
        or_not_found(OnDiscord::read(&self.around.guild_id, self.channel_id).await)
    }

    async fn name(&self) -> Result<String, Stopped> {
        let channel = OnDiscord::read_alone(&self.around.guild_id, self.channel_id).await;
        or_not_found(channel).map(|channel| channel.name)
    }

    fn role(&self, id: &str) -> Option<&Role> {
        let mut roles = self.around.server().roles.iter();
        roles.find(|role| role.id == id)
    }

    fn redraw_panel(&self) {
        let around = &self.around;
        refresh::soon(&around.engine, &around.guild_id, self.channel_id);
    }

    /// The line of the dashboard. What it tells is done: one that can't be written must not
    /// make it look refused.
    async fn note(&self, action: String, details: String) {
        let line = ActiveModel {
            guild_id: Set(self.around.guild_id.clone()),
            channel_id: Set(Some(self.channel_id.to_string())),
            user: Set(format!("{} ({})", self.user, self.user_id)),
            action: Set(action),
            context: Set(self.around.server().name.clone()),
            module: Set("Gestion des salons".to_string()),
            event_type: Set("Manuel".to_string()),
            details: Set(details),
            ..Default::default()
        };
        if let Err(error) = line.insert(self.around.db()).await {
            let channel_id = self.channel_id;
            tracing::error!(%error, channel_id, "journal du dashboard non écrit");
        }
    }
}

fn or_not_found(read: Result<OnDiscord, DiscordError>) -> Result<OnDiscord, Stopped> {
    read.map_err(|error| match error {
        DiscordError::Refused(404) => NOT_FOUND.into(),
        error => error.into(),
    })
}
