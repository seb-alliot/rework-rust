//! The channels, the roles, the roles of a member and their exclusions: each change is told
//! in the journals (`advancedLogs.ts`) and kept with what was there before
//! (`auditEvents.ts`).
mod channels;
pub mod known;
mod members;
mod pronouns;
mod roles;
pub mod states;
mod undone;

pub use members::deadline;

use runique::{prelude::*, translation::Lang};
use twilight_model::gateway::{event::Event, payload::incoming::GuildCreate};

use self::{
    known::Before,
    states::{ChannelState, MemberState, RoleState},
};
use crate::{
    LOGS,
    journal::{self, Entry, Who},
};
use base_database::db::now;
use base_discord::requests::messages::{
    Embed,
    components::{Button, Style},
};
use base_writing::format::iso_date;
use discord_shared::{calls::tag_of, failures::Failed, language::said, module::Heard, servers};

const MADE: u32 = 0x2a_9d8f;
const CHANGED: u32 = 0xf4_a261;
const GONE: u32 = 0xe6_3946;
/// Discord's own limit.
const LONGEST_VALUE: usize = 1024;

/// Heard even where the module is off: what is known must stay true until it is on again.
pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Some(guild)) = (&heard.guild_id, heard.event.guild_id()) else {
        return Ok(());
    };
    // Before anything is waited for: the next change may follow at once.
    let Some(change) = noted(heard, guild.get()) else {
        return Ok(());
    };
    if servers::ran_lately(&heard.engine, guild_id, LOGS).await? {
        // The audit log is waited for: not in the place of the next events.
        tokio::spawn(change.tell(heard.engine.clone(), guild.get()));
    }
    Ok(())
}

/// What there is to tell.
enum Change {
    ChannelMade(u64, ChannelState),
    ChannelChanged(u64, Option<ChannelState>, ChannelState),
    ChannelGone(u64, ChannelState),
    RoleMade(u64, RoleState),
    RoleChanged(u64, Option<RoleState>, RoleState),
    RoleGone(u64, Option<RoleState>),
    MemberChanged(Member, Option<MemberState>, MemberState),
}

struct Member {
    id: u64,
    tag: String,
}

/// What was there before, `None` for what was never heard of; nothing at all when nothing
/// is left to tell.
fn compared<T: PartialEq>(before: Before<T>, after: &T) -> Option<Option<T>> {
    match before {
        Before::Known(before) => (before != *after).then_some(Some(before)),
        Before::Unknown => Some(None),
        Before::Told => None,
    }
}

/// Keeps what the event says, and compares it with what was known.
fn noted(heard: &Heard, guild: u64) -> Option<Change> {
    let turn = heard.turn;
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                known::learn(server, turn);
            }
            None
        }
        // Back, it is described anew.
        Event::GuildDelete(_) => {
            known::forget_server(guild);
            None
        }
        Event::ChannelCreate(channel) => {
            let (id, state) = (channel.id.get(), ChannelState::of(channel)?);
            known::channel(guild, id, state.clone(), turn);
            Some(Change::ChannelMade(id, state))
        }
        Event::ChannelUpdate(channel) => {
            let (id, state) = (channel.id.get(), ChannelState::of(channel)?);
            let before = known::channel(guild, id, state.clone(), turn);
            let before = compared(before, &state)?;
            Some(Change::ChannelChanged(id, before, state))
        }
        Event::ChannelDelete(channel) => {
            let id = channel.id.get();
            known::forget_channel(guild, id);
            Some(Change::ChannelGone(id, ChannelState::of(channel)?))
        }
        Event::RoleCreate(made) => {
            let (id, state) = (made.role.id.get(), RoleState::from(&made.role));
            known::role(guild, id, state.clone(), turn);
            Some(Change::RoleMade(id, state))
        }
        Event::RoleUpdate(changed) => {
            let (id, state) = (changed.role.id.get(), RoleState::from(&changed.role));
            let before = known::role(guild, id, state.clone(), turn);
            let before = compared(before, &state)?;
            Some(Change::RoleChanged(id, before, state))
        }
        Event::RoleDelete(gone) => {
            let id = gone.role_id.get();
            Some(Change::RoleGone(id, known::forget_role(guild, id)))
        }
        Event::MemberAdd(add) => {
            let state = MemberState::from(&add.member);
            known::member(guild, add.member.user.id.get(), state, turn);
            None
        }
        Event::MemberRemove(left) => {
            known::forget_member(guild, left.user.id.get());
            None
        }
        Event::MemberUpdate(update) => {
            let (id, state) = (update.user.id.get(), MemberState::from(&**update));
            let before = known::member(guild, id, state.clone(), turn);
            let before = compared(before, &state)?;
            let member = Member {
                id,
                tag: tag_of(&update.user),
            };
            Some(Change::MemberChanged(member, before, state))
        }
        _ => None,
    }
}

impl Change {
    async fn tell(self, engine: AEngine, guild: u64) {
        let db = &engine.db;
        match self {
            Self::ChannelMade(id, channel) => channels::tell_made(db, guild, id, &channel).await,
            Self::ChannelGone(id, channel) => channels::tell_gone(db, guild, id, &channel).await,
            Self::ChannelChanged(id, before, after) => {
                channels::follow(&engine, guild, id, before, after).await;
            }
            Self::RoleMade(id, role) => roles::tell_made(db, guild, id, &role).await,
            Self::RoleGone(id, role) => roles::tell_gone(db, guild, id, role).await,
            Self::RoleChanged(id, before, after) => {
                roles::follow(db, guild, id, before, after).await;
            }
            Self::MemberChanged(member, before, after) => {
                members::follow(db, guild, &member, before, after).await;
            }
        }
    }
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}

fn yes_or_no(lang: Lang, is_so: bool) -> String {
    text(lang, if is_so { "yes" } else { "no" })
}

/// Shows the card of the channel or of the role: `logEntityCards.ts` answers it, and names
/// it in French only.
fn card_button(kind: &str, id: u64, label: &str) -> Button {
    Button::new(Style::Secondary, format!("logcard:{kind}:{id}"), label)
}

/// What the journals of the structure have in common: none is about what happens in a
/// channel.
struct Told {
    kind: &'static str,
    title: String,
    color: u32,
    fields: Vec<(String, String, bool)>,
    by: Option<Who>,
    button: Option<Button>,
}

impl Told {
    async fn send(self, db: &ADb, guild: u64, lang: Lang) {
        let entry = Entry {
            guild,
            channel: None,
            kind: self.kind,
            embed: Embed {
                title: self.title,
                color: self.color,
                fields: self.fields,
                timestamp: iso_date(&now()),
                ..Embed::default()
            },
            by: self.by,
            buttons: self.button.into_iter().collect(),
            files: Vec::new(),
        };
        journal::tell(db, lang, entry).await;
    }
}
