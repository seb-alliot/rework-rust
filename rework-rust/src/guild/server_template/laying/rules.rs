//! Whom the channels of the plan are open to. The server is closed to everyone and opened
//! to the member role: a newcomer without it sees nothing. Without that role nothing is
//! closed: there would be nobody to open to.
use base_discord::{
    requests::changes::Target,
    rights::permissions::{
        ADD_REACTIONS, CONNECT, CREATE_PRIVATE_THREADS, CREATE_PUBLIC_THREADS, EMBED_LINKS,
        MANAGE_CHANNELS, READ_MESSAGE_HISTORY, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, SPEAK,
        VIEW_CHANNEL,
    },
    server_content::channel_rules::NewRule,
};

const TALKS: u128 = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY;
/// An answer to a welcome is an emoji.
pub const READS: u128 = VIEW_CHANNEL | READ_MESSAGE_HISTORY | ADD_REACTIONS;
/// Without the threads, what the channel refuses would be written in one.
pub const WRITES: u128 =
    SEND_MESSAGES | SEND_MESSAGES_IN_THREADS | CREATE_PUBLIC_THREADS | CREATE_PRIVATE_THREADS;
/// Of the bot, where it alone writes.
pub const BOT_WRITES: u128 = READS | WRITES | EMBED_LINKS;

#[derive(Clone, Copy)]
pub struct Rules<'a> {
    /// Also the role everyone has.
    pub guild_id: &'a str,
    pub bot_id: &'a str,
    pub member: Option<&'a str>,
    pub unverified: Option<&'a str>,
    pub staff: Option<&'a str>,
}

impl Rules<'_> {
    fn everyone(&self, allowed: u128, denied: u128) -> NewRule {
        NewRule::new(Target::Role(self.guild_id), allowed, denied)
    }

    fn of_bot(&self, allowed: u128) -> NewRule {
        NewRule::new(Target::Member(self.bot_id), allowed, 0)
    }

    /// Closed to everyone means closed to the bot too, without a rule of its own.
    pub fn bot(&self) -> NewRule {
        self.of_bot(TALKS | MANAGE_CHANNELS)
    }

    /// Closed to everyone but the bot, and `role` with what it is allowed and denied.
    fn closed_but_to(&self, role: Option<&str>, allowed: u128, denied: u128) -> Vec<NewRule> {
        let role = role.map(|id| NewRule::new(Target::Role(id), allowed, denied));
        let mut rules = vec![self.everyone(0, VIEW_CHANNEL), self.bot()];
        rules.extend(role);
        rules
    }

    pub fn staff_only(&self) -> Vec<NewRule> {
        self.closed_but_to(self.staff, TALKS, 0)
    }

    /// The category of the captcha: it goes from the list of a member once verified.
    pub fn unverified_see(&self) -> Vec<NewRule> {
        self.closed_but_to(self.unverified, VIEW_CHANNEL, 0)
    }

    pub fn unverified_talk(&self) -> Vec<NewRule> {
        self.closed_but_to(self.unverified, TALKS, 0)
    }

    /// Those to verify see the voice channel without entering: each is let in in turn,
    /// or they would hear the codes of the others.
    pub fn unverified_wait(&self) -> Vec<NewRule> {
        let waits = |id| NewRule::new(Target::Role(id), VIEW_CHANNEL, CONNECT);
        let mut rules = vec![
            self.everyone(0, VIEW_CHANNEL | CONNECT),
            self.of_bot(VIEW_CHANNEL | CONNECT | SPEAK),
        ];
        rules.extend(self.unverified.map(waits));
        rules
    }

    pub fn members_talk(&self) -> Option<Vec<NewRule>> {
        self.member?;
        Some(self.closed_but_to(self.member, TALKS, 0))
    }

    /// Entering and speaking are said too: the server may refuse them to everyone.
    pub fn members_speak(&self) -> Option<Vec<NewRule>> {
        self.member?;
        Some(self.closed_but_to(self.member, VIEW_CHANNEL | CONNECT | SPEAK, 0))
    }

    /// A counter: nobody enters, or they would be alone there.
    pub fn members_see_a_counter(&self) -> Vec<NewRule> {
        let Some(member) = self.member else {
            return vec![self.everyone(0, CONNECT), self.bot()];
        };
        vec![
            self.everyone(0, VIEW_CHANNEL | CONNECT),
            self.bot(),
            NewRule::new(Target::Role(member), VIEW_CHANNEL, CONNECT),
        ]
    }

    /// The members, and `other` with them.
    fn viewers<'b>(&'b self, other: Option<&'b str>) -> impl Iterator<Item = &'b str> {
        self.member.into_iter().chain(other)
    }

    /// A category seen by the members and by `other`; `None` with nobody to open it to.
    pub fn seen_by_members(&self, other: Option<&str>) -> Option<Vec<NewRule>> {
        self.viewers(other).next()?;
        let mut rules = self.closed_but_to(None, 0, 0);
        let sees = |id| NewRule::new(Target::Role(id), VIEW_CHANNEL, 0);
        rules.extend(self.viewers(other).map(sees));
        Some(rules)
    }

    /// Read by the members and by `other`, written by the bot alone. Read by everyone
    /// when there is no role to open it to.
    pub fn read_by_members(&self, other: Option<&str>) -> Vec<NewRule> {
        if self.viewers(other).next().is_none() {
            return self.read_by_everyone();
        }
        let mut rules = vec![self.everyone(0, VIEW_CHANNEL)];
        let reads = |id| NewRule::new(Target::Role(id), READS, WRITES);
        rules.extend(self.viewers(other).map(reads));
        rules.push(self.of_bot(BOT_WRITES));
        rules
    }

    pub fn read_by_everyone(&self) -> Vec<NewRule> {
        vec![self.everyone(READS, WRITES), self.of_bot(BOT_WRITES)]
    }
}
