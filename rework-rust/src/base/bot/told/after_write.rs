//! Telling the bot what this server just wrote, when its process keeps that in
//! memory or copies it to Discord. The bot then does what its own route did
//! after the same write.
use runique::prelude::{Duration, Serialize, tokio, tracing};

/// The words a server refuses: kept in memory, copied to Discord's AutoMod and
/// shown on the pages open.
pub const BANNED_WORDS: &str = "banned_words";
/// The emojis and stickers a server refuses: kept in memory and shown on the
/// pages open.
pub const EMOJI_BANS: &str = "emoji_bans";
/// How nicknames are checked: kept in memory, copied to Discord's AutoMod and shown on
/// the pages open.
pub const NICKNAME_MODERATION: &str = "nickname_moderation";
/// The settings and the rules about the tags members display: kept in memory
/// and shown on the pages open.
pub const TAG_AUTOMOD: &str = "tag_automod";
/// What the staff decided about suspected double accounts: the bot learns from
/// it, and keeps what it learnt in memory.
pub const DETECTION_DECISIONS: &str = "detection_decisions";
/// Two accounts confirmed to be one member's: the bot gives them the same clan
/// on Discord. Told with `user1Id` and `user2Id`.
pub const LINKED_ACCOUNTS: &str = "linked_accounts";
/// A server joined or left a network: the bot keeps in memory which servers
/// share their data.
pub const NETWORK_SCOPE: &str = "network_scope";
/// A server's plan changed: the bot publishes the commands of the modules it
/// opens, and stops a custom bot the plan no longer covers.
pub const PLAN: &str = "plan";
/// The automatic answers of a server: kept in the memory of the bot.
pub const AUTO_RESPONSES: &str = "auto_responses";
/// A scheduled task was written, turned off or removed: the bot plans it again.
/// Told with `scheduleId`.
pub const SCHEDULE: &str = "schedule";
/// A scheduled task is to be done now. Told with `scheduleId`.
pub const SCHEDULE_RUN: &str = "schedule_run";
/// The message kept at the bottom of a channel was posted or removed. Told
/// with `channelId` and `messageId`, null when there is none left.
pub const STICKY_MESSAGE: &str = "sticky_message";
/// A block of the community site changed: its visitors read it again. Told
/// with `channel`, one of those of the bot's `siteLive.ts`.
pub const SITE: &str = "site";
/// A version of a page of the website is its draft again: the bot closes the shared editing
/// of the page, which starts from that draft. Told with `pageId`.
pub const SITE_PAGE_RESTORED: &str = "site_page_restored";
/// The transcript of a ticket was written: the bot copies it to the storage the
/// server chose, if any. Told with `transcriptId` and `ticketId`.
pub const TICKET_TRANSCRIPT: &str = "ticket_transcript";
/// A ticket was opened: the bot applies the automatic answers of the tickets,
/// and asks in the ticket the questions of its type that wait for an answer.
/// Told with `ticketId` and `asksQuestions`.
pub const TICKET_OPENED: &str = "ticket_opened";
/// Someone signed in answered a form: the bot applies the automatic answers that wait for
/// it. Told with `userId`, `formId` and `answers`.
pub const FORM_ANSWERED: &str = "form_answered";
/// The staff let a message back on the starboard: the bot counts its votes again and
/// posts it if they are enough. Told with `channelId` and `messageId`.
pub const STARBOARD_ENTRY: &str = "starboard_entry";

/// A tournament under way, or that just stopped, changed: the bot brings its message, its
/// votes and its live draw to what it is now, and settles the bets on the matches played.
/// Told with `tournamentId`.
pub const TOURNAMENT: &str = "tournament";

/// A module was turned on or off: the bot publishes the commands of the server again,
/// and gives the modules `turnedOn` their page on the server's website.
pub const MODULES_SWITCHED: &str = "modules_switched";
/// The end of the cell that follows the members in confidence was asked for: the bot
/// tells its members. Told with `stage`, `actorId` and `expiresAt`.
pub const WELLBEING_DISSOLUTION: &str = "wellbeing_dissolution";
/// A request held by the lock on administrator permissions was decided: the bot turns
/// off the buttons of the private messages it sent about it. Told with `requestId`.
pub const ADMIN_LOCK: &str = "admin_lock";
/// The lock on administrator permissions turned itself off: the bot keeps its settings in
/// memory.
pub const ADMIN_LOCK_SETTINGS: &str = "admin_lock_settings";
/// What Discord's own AutoMod does changed: the bot writes its rules there again.
pub const NATIVE_AUTOMOD: &str = "native_automod";
/// Which changes of the server are kept: the bot holds these settings in memory.
pub const KEPT_CHANGES: &str = "kept_changes";
/// The recording of the messages changed. Told with `startsReading`, for the bot to read
/// what is already on Discord, and `forgetsDeleted`, for it to forget the deleted and
/// edited messages it holds.
pub const MESSAGE_RECORDING: &str = "message_recording";
/// The word statistics were turned on: the bot goes through the messages it kept.
pub const WORD_STATISTICS: &str = "word_statistics";
/// The raid mode was turned off by hand: the bot forgets the arrivals it was counting.
pub const RAID_MODE: &str = "raid_mode";
/// The level of Shield went back above the one that holds the newcomers: the bot sends its
/// captcha to those who wait for it.
pub const HELD_NEWCOMERS: &str = "held_newcomers";
/// What each signal of the anti-spam weighs was worked out again: the bot keeps it in
/// memory.
pub const SPAM_WEIGHTS: &str = "spam_weights";
/// The staff judged an image: the bot reads its catalogue again, and shares the image
/// `confirmedHash` with every server once enough of them know it. Told with
/// `confirmedHash` and `fingerprint`, null for one that isn't shared.
pub const VISION_REVIEW: &str = "vision_review";
/// The channels whose name counts the members or who is online were laid out: the bot
/// writes their numbers now, without waiting for its next round.
pub const SERVER_COUNTERS: &str = "server_counters";

/// The winners of a lottery were announced: the bot adds its wheel to the announcement, an
/// animated picture only it draws. Told with `lotteryId`, `channelId` and `messageId`.
pub const LOTTERY_WHEEL: &str = "lottery_wheel";

const LONGEST_WAIT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Write<T> {
    guild_id: String,
    what: &'static str,
    about: T,
}

/// Tells the bot without waiting for it: the write is already saved, and a bot
/// that isn't running has nothing in memory.
pub fn tell_bot(guild_id: &str, written: &'static str) {
    tell_bot_about(guild_id, written, ());
}

/// The same with what the bot needs to know about the write.
pub fn tell_bot_about(
    guild_id: &str,
    written: &'static str,
    about: impl Serialize + Send + Sync + 'static,
) {
    let told = Write {
        guild_id: guild_id.to_string(),
        what: written,
        about,
    };
    tokio::spawn(async move {
        if let Err(why) = super::send_to_bot_and_wait("data-changed", &told, LONGEST_WAIT).await {
            tracing::warn!(written, why, "bot non prévenu d'une écriture");
        }
    });
}

/// Tells the visitors of a server's website that one of its blocks changed:
/// `module:{key}`, `comments:{page_id}`, `forum:{category or topic}`,
/// `forum:index` or `user:{user_id}`. A server without a site ignores it.
pub fn tell_site(guild_id: &str, channel: impl Into<String>) {
    #[derive(Serialize)]
    struct Block {
        channel: String,
    }

    let channel = channel.into();
    tell_bot_about(guild_id, SITE, Block { channel });
}
