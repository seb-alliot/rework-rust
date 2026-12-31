//! What an action needs to know of a click: who, where, and what they may do.
use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    server_content::server::{self, Member},
};
use discord_shared::sending::calls::Call;
use guild_temp_voice::{
    acting::{Acting, Action, Refusal, Role, may_act},
    open::{self, TempChannel},
    presentation::Presentation,
    reservation::Offer,
    settings::ModuleSettings,
};

use super::answers::Answers;
use crate::{
    actions::Stop,
    around::Around,
    channel::held::held,
    panel::{icons::Icons, refresh},
    texts::panel,
};

pub struct Click<'a> {
    pub call: &'a Call,
    pub answers: &'a Answers<'a>,
    pub around: Around,
    /// The temporary channel it is about: a card may be answered from elsewhere.
    pub channel_id: String,
    /// As it was at the click, then at the last [`Self::look_again`].
    pub open: TempChannel,
    pub role: Role,
    /// What they hold on the server; `None` for who can't be read.
    permissions: Option<u128>,
    /// Someone who only passes by has the role of the staff too, but isn't of it.
    pub is_staff: bool,
    pub settings: ModuleSettings,
    pub presentation: Presentation,
    /// What the button to reserve offers them.
    pub offer: Offer,
    pub icons: Icons,
    pub outcome: Outcome,
}

/// What the journal can't see by itself.
#[derive(Default)]
pub struct Outcome {
    /// The action wasn't theirs to do.
    pub is_refused: bool,
    /// Taken out of the voice channel: Discord may not have told it yet.
    pub taken_out: Vec<String>,
    /// Moved or disconnected for want of the role the channel is reserved for.
    pub without_role: Vec<String>,
    /// Where they were moved.
    pub moved_to: Option<String>,
    /// The former owner, then the new one.
    pub owners: Option<(String, String)>,
}

impl<'a> Click<'a> {
    /// `None` for a server without settings. Asks Discord: the click is acknowledged first.
    pub async fn read(
        call: &'a Call,
        answers: &'a Answers<'a>,
        channel_id: &str,
        open: TempChannel,
    ) -> Result<Option<Self>, DiscordError> {
        let Some(around) = Around::read(&call.engine, &open.guild_id).await? else {
            return Ok(None);
        };
        answers.speak(around.lang);
        let member = who_clicks(call, &around.guild_id).await;
        let member = member.as_ref();
        let permissions = member.map(|member| held(around.server(), member, &[]));
        let settings = ModuleSettings::read(around.db(), &around.guild_id).await;
        let generator_id = open.generator_id.as_deref();
        let presentation = Presentation::in_channel(&settings, &around.generators, generator_id);
        let roles = member.map(|member| member.role_ids().map(str::to_string).collect());
        let roles: Vec<String> = roles.unwrap_or_default();
        Ok(Some(Self {
            role: role_in(&around, &call.user_id, permissions, &open),
            permissions,
            is_staff: member.is_some_and(|member| around.is_staff(member)),
            offer: settings
                .reservation
                .offer(&roles, presentation.without_role),
            presentation,
            settings,
            icons: Icons::read().await,
            channel_id: channel_id.to_string(),
            outcome: Outcome::default(),
            call,
            answers,
            around,
            open,
        }))
    }

    pub fn is_owner(&self) -> bool {
        self.open.owner_id == self.call.user_id
    }

    /// The channel as it is remembered now, which an action may have changed.
    pub fn open_now(&self) -> TempChannel {
        open::read(&self.channel_id).unwrap_or_else(|| self.open.clone())
    }

    /// Who owns the channel now, and what the member may then do: it may have been given
    /// away or closed since the click. To call once the turn of the channel has come.
    pub fn look_again(&mut self) -> Result<(), Stop> {
        let lang = self.around.lang;
        let Some(open) = open::read(&self.channel_id) else {
            return Err(Stop::Told(panel(lang, "err_not_temp")));
        };
        self.role = role_in(&self.around, &self.call.user_id, self.permissions, &open);
        self.open = open;
        Ok(())
    }

    /// Stops who isn't the owner, nor of the staff.
    pub fn stop_strangers(&mut self) -> Result<(), Stop> {
        if self.is_owner() || self.is_staff {
            return Ok(());
        }
        Err(self.refuse(panel(self.around.lang, "err_owner_only")))
    }

    /// Tells `why` the action isn't theirs to do, which the journal notes as such.
    pub fn refuse(&mut self, why: String) -> Stop {
        self.outcome.is_refused = true;
        Stop::Told(why)
    }

    pub fn may(&self, action: Action) -> Result<(), Refusal> {
        let rights = &self.settings.staff_rights;
        may_act(self.role, action, rights, self.around.lang)
    }

    /// The text `name` of the panel after the icon.
    pub fn text(&self, icon: &str, name: &str) -> String {
        self.icons.before(icon, &panel(self.around.lang, name))
    }

    /// Writes the public panel again after an action, even one that stopped halfway.
    pub fn refresh_after<T>(&self, done: &Result<T, Stop>) {
        if !matches!(done, Err(Stop::Told(_))) {
            let around = &self.around;
            refresh::soon(&around.engine, &around.guild_id, &self.channel_id);
        }
    }
}

fn role_in(
    around: &Around,
    member_id: &str,
    permissions: Option<u128>,
    open: &TempChannel,
) -> Role {
    let acting = permissions.map(|permissions| Acting {
        id: member_id,
        permissions,
    });
    Role::of(acting.as_ref(), &open.owner_id, around.server().owner_id())
}

/// `None` for who can't be read: they get no right they may not have.
async fn who_clicks(call: &Call, guild_id: &str) -> Option<Member> {
    // In a private message, Discord doesn't say who they are on the server.
    if let Some(member) = call.described_member() {
        return Some(member);
    }
    let member_id = call.user_id.as_str();
    let asked = server::ask_member(guild_id, member_id).await;
    asked.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, member_id, "auteur du clic illisible");
        None
    })
}
