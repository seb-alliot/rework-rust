//! What each action needs: a module, permissions of the bot, a member within its reach.
// Bot: workflow/actionPermissions.ts, and the tables of workflow/effects.ts.
use base_discord::rights::permissions::{
    ADD_REACTIONS, CREATE_PUBLIC_THREADS, EMBED_LINKS, MANAGE_CHANNELS, MANAGE_MESSAGES,
    MANAGE_NICKNAMES, MANAGE_ROLES, READ_MESSAGE_HISTORY, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS,
    VIEW_CHANNEL,
};

/// A permission of Discord, with its French name.
pub type Permission = (&'static str, u128);

const SEE: Permission = ("Voir le salon", VIEW_CHANNEL);
pub const WRITE: Permission = ("Envoyer des messages", SEND_MESSAGES);
pub const WRITE_IN_THREADS: Permission = (
    "Envoyer des messages dans les fils",
    SEND_MESSAGES_IN_THREADS,
);
const EMBED: Permission = ("Intégrer des liens", EMBED_LINKS);
const READ_PAST: Permission = ("Voir les anciens messages", READ_MESSAGE_HISTORY);
const REACT: Permission = ("Ajouter des réactions", ADD_REACTIONS);
const MANAGE_POSTED: Permission = ("Gérer les messages", MANAGE_MESSAGES);
const OPEN_THREADS: Permission = ("Créer des fils publics", CREATE_PUBLIC_THREADS);
const MANAGE_PLACES: Permission = ("Gérer les salons", MANAGE_CHANNELS);
const RENAME_MEMBERS: Permission = ("Gérer les pseudos", MANAGE_NICKNAMES);
const GIVE_ROLES: Permission = ("Gérer les rôles", MANAGE_ROLES);

/// The channel an action happens in.
#[derive(Clone, Copy)]
pub enum Where {
    /// The one given to it.
    Given,
    /// The one of the message given to it.
    OfMessage,
    /// The one the server keeps for its logs.
    Logs,
}

impl Where {
    /// The port it is known from, `None` for what the server keeps.
    pub fn port(self) -> Option<&'static str> {
        match self {
            Self::Given => Some("channel"),
            Self::OfMessage => Some("message"),
            Self::Logs => None,
        }
    }
}

pub fn needed_in_channel(kind: &str) -> Option<(Where, &'static [Permission])> {
    let needed: (Where, &'static [Permission]) = match kind {
        "SendMessage" => (Where::Given, &[SEE, WRITE]),
        "SendEmbed" => (Where::Given, &[SEE, WRITE, EMBED]),
        "KeepMessage" => (Where::Given, &[SEE, WRITE, READ_PAST]),
        "CreateThread" => (Where::Given, &[SEE, OPEN_THREADS]),
        "RenameChannel" | "SetSlowmode" => (Where::Given, &[SEE, MANAGE_PLACES]),
        "LockChannel" | "UnlockChannel" => (Where::Given, &[SEE, MANAGE_PLACES, GIVE_ROLES]),
        "ReplyToMessage" => (Where::OfMessage, &[SEE, WRITE, READ_PAST]),
        "AddReaction" => (Where::OfMessage, &[SEE, READ_PAST, REACT]),
        "DeleteMessage" => (Where::OfMessage, &[SEE, MANAGE_POSTED]),
        "PinMessage" => (Where::OfMessage, &[SEE, READ_PAST, MANAGE_POSTED]),
        "SendLogMessage" => (Where::Logs, &[SEE, WRITE, EMBED]),
        _ => return None,
    };
    Some(needed)
}

/// Not the sanctions: whether a member can be sanctioned says it too.
pub fn needed_on_server(kind: &str) -> Option<Permission> {
    match kind {
        "CreateTicket" => Some(MANAGE_PLACES),
        "SetNickname" => Some(RENAME_MEMBERS),
        _ => None,
    }
}

/// The module an action belongs to, and its name in French.
pub fn module_of(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        "TimeoutMember" | "KickMember" | "BanMember" => Some(("sanctions", "Sanctions")),
        "CreateTicket" => Some(("tickets", "Tickets")),
        "GiveCoins" | "RemoveCoins" => Some(("economy", "Économie")),
        "GiveXp" => Some(("leveling", "Leveling")),
        _ => None,
    }
}

/// What the bot has to be able to do to a member.
#[derive(Clone, Copy)]
pub enum Deed {
    Rename,
    TimeOut,
    Kick,
    Ban,
    /// Nothing, but they can't be a bot.
    Reward,
}

/// With what is said of a member it can't be done to.
pub fn deed_of(kind: &str) -> Option<(Deed, &'static str)> {
    match kind {
        "SetNickname" => Some((Deed::Rename, "est au-dessus du bot")),
        "TimeoutMember" => Some((Deed::TimeOut, "ne peut pas être modéré")),
        "KickMember" => Some((Deed::Kick, "ne peut pas être expulsé")),
        "BanMember" => Some((Deed::Ban, "ne peut pas être banni")),
        "GiveCoins" | "RemoveCoins" => Some((Deed::Reward, "est un bot, sans solde")),
        "GiveXp" => Some((Deed::Reward, "est un bot, sans niveau")),
        _ => None,
    }
}
