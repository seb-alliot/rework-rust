//! The bots Kotbo knows and can take over from. The first one that has a name keeps it.
use super::{
    KnownBot,
    profiles::{AS_MEE6, SUPPORT, USUAL_LEVELS},
    traces::{
        JOURNAL_CHANNEL, JOURNAL_CHANNEL_OF_RAIDPROTECT, LEVEL_CHANNEL, LEVEL_ROLES, LOG_CHANNEL,
        OPEN_TICKETS, ROLE_CHANNEL, TICKET_CATEGORY, WELCOME_CHANNEL,
    },
};

pub static KNOWN_BOTS: [KnownBot; 22] = [
    KnownBot {
        key: "mee6",
        label: "MEE6",
        usernames: &["mee6"],
        covers: &["welcome", "leveling", "automod", "reactionRoles"],
        traces: &[&LEVEL_ROLES, &LEVEL_CHANNEL],
        leveling: Some(&AS_MEE6),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "dyno",
        label: "Dyno",
        usernames: &["dyno"],
        covers: &["welcome", "automod", "reactionRoles", "logs"],
        traces: &[&LOG_CHANNEL],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "carlbot",
        label: "Carl-bot",
        usernames: &["carl-bot", "carlbot", "carl"],
        covers: &["welcome", "reactionRoles", "automod", "tickets", "logs"],
        traces: &[&ROLE_CHANNEL, &TICKET_CATEGORY],
        tickets: Some(&SUPPORT),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "ticket-tool",
        label: "Ticket Tool",
        usernames: &["ticket tool", "tickettool"],
        covers: &["tickets"],
        traces: &[&TICKET_CATEGORY, &OPEN_TICKETS],
        tickets: Some(&SUPPORT),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "ticketsbot",
        label: "Tickets",
        usernames: &["tickets", "ticketsbot", "tickets.bot"],
        covers: &["tickets"],
        traces: &[&TICKET_CATEGORY],
        tickets: Some(&SUPPORT),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "yagpdb",
        label: "YAGPDB",
        usernames: &["yagpdb.xyz", "yagpdb"],
        covers: &["welcome", "automod", "reactionRoles", "logs"],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "probot",
        label: "ProBot",
        usernames: &["probot"],
        covers: &["welcome", "automod", "leveling"],
        traces: &[&LEVEL_ROLES],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "arcane",
        label: "Arcane",
        usernames: &["arcane"],
        covers: &["welcome", "leveling"],
        traces: &[&LEVEL_ROLES],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "tatsu",
        label: "Tatsu",
        usernames: &["tatsu", "tatsumaki"],
        covers: &["leveling"],
        traces: &[&LEVEL_ROLES],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "amari",
        label: "Amari",
        usernames: &["amaribot", "amari"],
        covers: &["leveling"],
        traces: &[&LEVEL_ROLES],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "wick",
        label: "Wick",
        usernames: &["wick"],
        covers: &["automod", "logs"],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "sapphire",
        label: "Sapphire",
        usernames: &["sapphire"],
        covers: &["welcome", "automod", "reactionRoles", "tickets"],
        tickets: Some(&SUPPORT),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "statbot",
        label: "Statbot",
        usernames: &["statbot"],
        covers: &["stats"],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "invite-tracker",
        label: "InviteTracker",
        usernames: &["invitetracker", "invite tracker", "invitelogger"],
        covers: &["stats", "welcome"],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "koya",
        label: "Koya",
        usernames: &["koya", "koya bot"],
        covers: &["welcome", "leveling", "automod"],
        traces: &[&LEVEL_ROLES, &WELCOME_CHANNEL],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "reaction-roles",
        label: "Reaction Roles",
        usernames: &[
            "reaction roles",
            "reactionroles",
            "reaction role",
            "reactionrole",
        ],
        covers: &["reactionRoles"],
        traces: &[&ROLE_CHANNEL],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "ascend",
        label: "ASCEND",
        usernames: &["ascend", "ascend bot"],
        covers: &["leveling"],
        traces: &[&LEVEL_ROLES],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "botrix",
        label: "BotRix",
        usernames: &["botrix", "botrix live"],
        covers: &["automod"],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "draftbot",
        label: "DraftBot",
        usernames: &["draftbot", "draft bot"],
        covers: &["welcome", "leveling", "automod", "reactionRoles", "logs"],
        traces: &[&LEVEL_ROLES, &ROLE_CHANNEL],
        leveling: Some(&USUAL_LEVELS),
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "bounsbot",
        label: "Bouns'Bot",
        usernames: &["bouns'bot", "bounsbot", "bouns bot", "bouns"],
        covers: &["welcome", "leveling", "automod", "tickets", "logs"],
        traces: &[&LEVEL_ROLES, &TICKET_CATEGORY, &JOURNAL_CHANNEL],
        leveling: Some(&USUAL_LEVELS),
        tickets: Some(&SUPPORT),
    },
    KnownBot {
        key: "raidprotect",
        label: "RaidProtect",
        usernames: &["raidprotect", "raid protect"],
        covers: &["automod", "logs"],
        traces: &[&JOURNAL_CHANNEL_OF_RAIDPROTECT],
        ..KnownBot::NOTHING
    },
    KnownBot {
        key: "vaaticket",
        label: "Vaaticket",
        usernames: &["vaaticket", "vaa ticket"],
        covers: &["tickets"],
        traces: &[&TICKET_CATEGORY],
        tickets: Some(&SUPPORT),
        ..KnownBot::NOTHING
    },
];
