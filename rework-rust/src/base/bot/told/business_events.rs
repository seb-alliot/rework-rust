//! Announcing on the bot's bus what a write made here means for the server: a
//! ticket closed, a level gained, a tournament won. The automations, the
//! quests and the achievements listen there, in the bot's process.
//!
//! Announced once the write is committed, never before. Each event has the
//! shape `packages/core/src/eventBus.types.ts` gives it, without `guildId` nor
//! `timestamp`, added by [`announce`].
use runique::{
    chrono::Utc,
    prelude::{
        Duration, Serialize,
        serde_json::{Map, Value, to_value},
        tokio, tracing,
    },
};

use super::cascade;

const LONGEST_WAIT: Duration = Duration::from_secs(5);
/// Between two tries, while the bot restarts.
const BEFORE_RETRIES: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(15),
];

/// An amount a member gets back.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refund {
    pub user_id: String,
    pub amount: i64,
}

/// What a member won in a bet, their stake left out.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetWinner {
    pub user_id: String,
    pub net_gain: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetLoser {
    pub user_id: String,
    pub lost: i64,
}

/// One answer of a form, under the question as it was asked.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormAnswer {
    pub label: String,
    pub value: String,
}

/// A ticket, as every event about one tells it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketTold {
    pub ticket_id: String,
    pub user_id: String,
    pub user_tag: String,
    pub channel_id: Option<String>,
    pub ticket_type_id: Option<String>,
    pub ticket_type_label: Option<String>,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anonymous: Option<bool>,
}

/// Who was let in a ticket, or taken out of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketParticipant {
    pub ticket_id: String,
    pub target_id: String,
    /// `user`, `role`.
    pub target_type: &'static str,
    pub actor_id: String,
    pub channel_id: Option<String>,
}

/// What became of a ticket, and by whom.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketStep {
    #[serde(flatten)]
    pub ticket: TicketTold,
    /// The staff member, or the member themselves.
    pub actor_id: String,
    pub claimed_by_id: Option<String>,
    pub priority: String,
    pub tags: Vec<String>,
}

#[derive(Serialize)]
#[serde(tag = "event", content = "payload", rename_all_fields = "camelCase")]
pub enum BusinessEvent {
    #[serde(rename = "absence:approved")]
    AbsenceApproved {
        absence_id: String,
        user_id: String,
        absence_type: String,
        reason: String,
        start_date: String,
        end_date: Option<String>,
    },
    #[serde(rename = "absence:ended")]
    AbsenceEnded {
        absence_id: String,
        user_id: String,
        absence_type: String,
        reason: String,
    },
    #[serde(rename = "aegis:alert")]
    AegisAlert {
        detection_id: String,
        user_id: String,
        channel_id: String,
        /// `TOXIC`, `HARASSMENT`, `CONFLICT`, `DISTRESS`.
        category: String,
        /// Out of a hundred: how toxic, or how strong for a distress.
        score: Option<i64>,
        /// `PENDING`, `AUTO`.
        status: String,
    },
    #[serde(rename = "automod:triggered")]
    AutomodTriggered {
        user_id: String,
        channel_id: String,
        rule: String,
        matched_content: Option<String>,
        /// `DELETE`, `WARN`, `TIMEOUT`, `LOG`, `CENSOR`.
        action: &'static str,
    },
    #[serde(rename = "ban-appeal:decided")]
    BanAppealDecided {
        appeal_id: String,
        user_id: String,
        user_tag: String,
        staff_id: String,
        /// `ACCEPTED`, `DENIED`, `DENIED_PERMANENT`.
        decision: &'static str,
        reason: String,
    },
    #[serde(rename = "ban-appeal:submitted")]
    BanAppealSubmitted {
        appeal_id: String,
        user_id: String,
        user_tag: String,
        sanction_count: i64,
    },
    #[serde(rename = "bet:refunded")]
    BetRefunded {
        bet_id: String,
        subject: String,
        season: i64,
        reason: String,
        refunded: Vec<Refund>,
    },
    #[serde(rename = "bet:resolved")]
    BetResolved {
        bet_id: String,
        subject: String,
        season: i64,
        shape: String,
        pot: i64,
        winning_side_label: String,
        winners: Vec<BetWinner>,
        losers: Vec<BetLoser>,
        resolved_by_id: Option<String>,
    },
    #[serde(rename = "channel:health-alert")]
    ChannelHealthAlert {
        channel_id: String,
        /// `OVERLOADED`, `UNDERUSED`, `DEAD`.
        status: &'static str,
        reason: String,
        messages_per_day: f64,
        /// Kotbo already split or archived the channel by itself.
        applied: bool,
    },
    #[serde(rename = "clan:debt-cleared")]
    ClanDebtCleared { user_id: String, repaid: i64 },
    #[serde(rename = "clan:debt-opened")]
    ClanDebtOpened {
        user_id: String,
        amount: i64,
        /// Everything the member owes now.
        total: i64,
        source: &'static str,
    },
    /// Never who wrote it: an automation must not be able to tell.
    #[serde(rename = "confession:posted")]
    ConfessionPosted {
        channel_id: String,
        message_id: String,
        number: i64,
        content: String,
    },
    #[serde(rename = "counting:broken")]
    CountingBroken {
        channel_id: String,
        user_id: String,
        /// The number lost.
        count: i64,
    },
    /// The number before this one, and this one.
    #[serde(rename = "counting:counted")]
    CountingCounted {
        channel_id: String,
        user_id: String,
        before: i64,
        after: i64,
    },
    #[serde(rename = "drop:claimed")]
    DropClaimed {
        channel_id: String,
        user_id: String,
        /// `XP`, `RPG_XP`, `CLAN_POINTS`, `COINS` or `RPG_ITEM`.
        drop_type: String,
        amount: i64,
    },
    #[serde(rename = "event:published")]
    EventPublished {
        event_id: String,
        title: String,
        channel_id: Option<String>,
    },
    #[serde(rename = "event:registered")]
    EventRegistered {
        event_id: String,
        title: String,
        user_id: String,
        registrations: u64,
        /// 0 for an event without a limit.
        max_entries: i64,
    },
    #[serde(rename = "form:submitted")]
    FormSubmitted {
        form_id: String,
        form_name: String,
        submission_id: String,
        user_id: Option<String>,
        author_name: String,
        answers: Vec<FormAnswer>,
    },
    #[serde(rename = "fun:game-won")]
    FunGameWon {
        /// `guess_number`, `emoji_riddle`.
        game: &'static str,
        user_id: String,
        channel_id: String,
        message_id: String,
        content: String,
        answer: String,
    },
    #[serde(rename = "giveaway:ended")]
    GiveawayEnded {
        giveaway_id: String,
        prize: String,
        channel_id: String,
        participant_count: i64,
        winner_count: i64,
    },
    #[serde(rename = "giveaway:entry")]
    GiveawayEntry {
        giveaway_id: String,
        user_id: String,
        prize: String,
        channel_id: String,
        participant_count: i64,
    },
    #[serde(rename = "giveaway:winner")]
    GiveawayWinner {
        giveaway_id: String,
        user_id: String,
        prize: String,
        channel_id: String,
    },
    #[serde(rename = "level:up")]
    LevelUp {
        user_id: String,
        previous_level: i64,
        level: i64,
    },
    #[serde(rename = "lottery:tickets-bought")]
    LotteryTicketsBought {
        lottery_id: String,
        title: String,
        user_id: String,
        tickets: i64,
        held: i64,
        total: i64,
    },
    #[serde(rename = "lottery:winner")]
    LotteryWinner {
        lottery_id: String,
        title: String,
        user_id: String,
        rank: i64,
        prize: String,
    },
    #[serde(rename = "quest:completed")]
    QuestCompleted {
        user_id: String,
        quest_id: String,
        name: String,
        coins: i64,
        xp: i64,
    },
    #[serde(rename = "recruitment:hired")]
    RecruitmentHired {
        candidature_id: String,
        user_id: String,
        staff_id: Option<String>,
        grade: String,
    },
    #[serde(rename = "recruitment:rejected")]
    RecruitmentRejected {
        candidature_id: String,
        user_id: String,
        staff_id: Option<String>,
        reason: String,
    },
    #[serde(rename = "rpg:arena-duel")]
    RpgArenaDuel {
        user_id: String,
        opponent_id: String,
        victory: bool,
        rating: i64,
        streak: i64,
    },
    #[serde(rename = "rpg:campaign-chapter")]
    RpgCampaignChapter {
        user_id: String,
        chapter_title: String,
        /// The last chapter: the campaign is over.
        finished: bool,
    },
    #[serde(rename = "rpg:dungeon-cleared")]
    RpgDungeonCleared {
        user_id: String,
        dungeon_name: String,
        floors: i64,
        xp: i64,
        coins: i64,
        first_clear: bool,
    },
    #[serde(rename = "rpg:fish-caught")]
    RpgFishCaught {
        user_id: String,
        fish_name: String,
        rarity: String,
        coins: i64,
        xp: i64,
        new_species: bool,
    },
    #[serde(rename = "rpg:guild-building")]
    RpgGuildBuilding {
        user_id: String,
        guild_name: String,
        building_name: String,
        level: i64,
        cost: i64,
    },
    #[serde(rename = "rpg:raid-rewarded")]
    RpgRaidRewarded {
        user_id: String,
        boss_name: String,
        victory: bool,
        xp: i64,
        coins: i64,
    },
    /// The floors cleared before the action, and after it.
    #[serde(rename = "rpg:tower-climbed")]
    RpgTowerClimbed {
        user_id: String,
        before: i64,
        after: i64,
    },
    #[serde(rename = "sanction:applied")]
    SanctionApplied {
        target_id: String,
        target_tag: String,
        moderator_id: String,
        moderator_tag: String,
        /// `WARN`, `KICK`, `TIMEOUT`, `TEMP_BAN`, `BAN`, `SOFTBAN`, `JAIL`.
        #[serde(rename = "type")]
        kind: &'static str,
        reason: Option<String>,
        duration: Option<i64>,
        sanction_id: Option<String>,
    },
    #[serde(rename = "sanction:revoked")]
    SanctionRevoked {
        target_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        target_tag: Option<String>,
        moderator_id: String,
        /// `UNBAN`, `UNTIMEOUT`, `UNMUTE`, `UNWARN`.
        #[serde(rename = "type")]
        kind: &'static str,
        sanction_id: Option<String>,
    },
    #[serde(rename = "season:ended")]
    SeasonEnded {
        season_id: String,
        number: i64,
        name: String,
        participants: i64,
        winner_id: Option<String>,
        winner_xp: i64,
    },
    #[serde(rename = "season:started")]
    SeasonStarted {
        season_id: String,
        number: i64,
        name: String,
        end_date: String,
    },
    #[serde(rename = "shop:order-completed")]
    ShopOrderCompleted {
        order_id: String,
        offer_name: String,
        buyer_id: String,
        recipient_id: String,
        price: i64,
    },
    #[serde(rename = "shop:order-refused")]
    ShopOrderRefused {
        order_id: String,
        offer_name: String,
        buyer_id: String,
        recipient_id: String,
        staff_id: String,
        price: i64,
        reason: String,
    },
    /// By the planning or a list: `title` as it was written, `priority` as it is kept.
    #[serde(rename = "staff:task-completed")]
    StaffTaskCompleted {
        task_id: String,
        /// Who had it to do.
        user_id: String,
        title: String,
        /// `LOW`, `MEDIUM`, `HIGH`.
        priority: String,
    },
    #[serde(rename = "starboard:featured")]
    StarboardFeatured {
        entry_id: String,
        author_id: String,
        channel_id: String,
        message_id: String,
        star_channel_id: String,
        star_message_id: String,
        score: i64,
        featured_count: i64,
    },
    #[serde(rename = "starboard:removed")]
    StarboardRemoved {
        entry_id: String,
        author_id: String,
        channel_id: String,
        message_id: String,
        reason: String,
        score: i64,
    },
    #[serde(rename = "suggestion:created")]
    SuggestionCreated {
        suggestion_id: String,
        user_id: String,
        username: String,
        title: Option<String>,
        category: Option<String>,
        content: String,
        channel_id: String,
        /// `None` when the suggestion couldn't be posted.
        message_id: Option<String>,
    },
    #[serde(rename = "suggestion:threshold-reached")]
    SuggestionThresholdReached {
        suggestion_id: String,
        user_id: String,
        username: String,
        title: Option<String>,
        category: Option<String>,
        content: String,
        upvotes: i64,
        downvotes: i64,
        threshold: i64,
        channel_id: Option<String>,
        message_id: Option<String>,
    },
    #[serde(rename = "member:birthday")]
    MemberBirthday { user_id: String },
    #[serde(rename = "member:join:invite")]
    MemberJoinInvite {
        user_id: String,
        user_tag: String,
        is_bot: bool,
        invite_code: String,
        inviter_id: Option<String>,
    },
    #[serde(rename = "member:messages-counted")]
    MemberMessagesCounted {
        user_id: String,
        before: i64,
        after: i64,
    },
    /// In hours.
    #[serde(rename = "member:voice-counted")]
    MemberVoiceCounted {
        user_id: String,
        before: f64,
        after: f64,
    },
    #[serde(rename = "reputation:given")]
    ReputationGiven {
        vote_id: String,
        giver_id: String,
        receiver_id: String,
        reason: Option<String>,
        channel_id: Option<String>,
        message_id: Option<String>,
        total: i64,
        before: i64,
        after: i64,
    },
    #[serde(rename = "suggestion:resolved")]
    SuggestionResolved {
        suggestion_id: String,
        user_id: String,
        username: String,
        title: Option<String>,
        category: Option<String>,
        content: String,
        /// `APPROVED`, `IN_PROGRESS`, `REJECTED`, `IMPLEMENTED`.
        status: &'static str,
        /// `PENDING`, `APPROVED`, `IN_PROGRESS`, `REJECTED`, `IMPLEMENTED`.
        previous_status: &'static str,
        response_text: String,
        responded_by_id: Option<String>,
        upvotes: i64,
        downvotes: i64,
    },
    #[serde(rename = "tempvoice:created")]
    TempVoiceCreated { channel_id: String, user_id: String },
    #[serde(rename = "ticket:archived")]
    TicketArchived(TicketStep),
    #[serde(rename = "ticket:claimed")]
    TicketClaimed(TicketStep),
    /// `opened_at` in milliseconds.
    #[serde(rename = "ticket:closed")]
    TicketClosed {
        #[serde(flatten)]
        ticket: TicketTold,
        closed_by_id: String,
        claimed_by_id: Option<String>,
        opened_at: i64,
    },
    #[serde(rename = "ticket:created")]
    TicketCreated(TicketTold),
    #[serde(rename = "ticket:deleted")]
    TicketDeleted(TicketStep),
    /// Written in the ticket by anyone but a bot.
    #[serde(rename = "ticket:message")]
    TicketMessage {
        ticket_id: String,
        message_id: String,
        author_id: String,
        /// Who opened the ticket.
        user_id: String,
        anonymous: bool,
        channel_id: Option<String>,
    },
    #[serde(rename = "ticket:participant_added")]
    TicketParticipantAdded(TicketParticipant),
    #[serde(rename = "ticket:participant_removed")]
    TicketParticipantRemoved(TicketParticipant),
    /// The first mark of the ticket, never one changed later.
    #[serde(rename = "ticket:rated")]
    TicketRated {
        #[serde(skip_serializing_if = "Option::is_none")]
        anonymous: Option<bool>,
        ticket_id: String,
        user_id: String,
        user_tag: String,
        staff_id: Option<String>,
        /// From 1 to 5.
        rating: i64,
        channel_id: Option<String>,
        ticket_type_label: Option<String>,
        subject: String,
    },
    #[serde(rename = "ticket:reopened")]
    TicketReopened(TicketStep),
    #[serde(rename = "ticket:unclaimed")]
    TicketUnclaimed(TicketStep),
    /// Renamed, transferred, or its properties changed.
    #[serde(rename = "ticket:updated")]
    TicketUpdated(TicketStep),
    #[serde(rename = "tournament:finished")]
    TournamentFinished {
        tournament_id: String,
        title: String,
        champion_user_id: Option<String>,
        champion_name: String,
        participant_count: i64,
        url: String,
    },
    #[serde(rename = "tournament:match-played")]
    TournamentMatchPlayed {
        tournament_id: String,
        title: String,
        match_number: i64,
        winner_user_id: Option<String>,
        winner_name: String,
        opponent_names: Vec<String>,
        score: String,
        url: String,
    },
    #[serde(rename = "tournament:started")]
    TournamentStarted {
        tournament_id: String,
        title: String,
        participant_count: i64,
        url: String,
    },
    #[serde(rename = "verification:passed")]
    VerificationPassed {
        user_id: String,
        /// `SECURITY`, `CAPTCHA`.
        method: &'static str,
    },
}

/// What the bot receives: the event, with the server and the moment.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Announced {
    event: Value,
    payload: Map<String, Value>,
    /// How many automations led to it.
    cascade: u32,
}

impl Announced {
    fn new(guild_id: &str, event: &BusinessEvent) -> Option<Self> {
        let mut written = to_value(event).ok()?;
        let Value::Object(mut payload) = written.get_mut("payload")?.take() else {
            return None;
        };
        payload.insert("guildId".to_string(), guild_id.into());
        payload.insert(
            "timestamp".to_string(),
            Utc::now().timestamp_millis().into(),
        );
        Some(Self {
            event: written.get_mut("event")?.take(),
            payload,
            cascade: cascade::current(),
        })
    }
}

/// Announces an event without waiting for the bot: the write is already saved. Only a bot
/// that isn't there is asked again: one that is too slow may have published it.
pub fn announce(guild_id: &str, event: &BusinessEvent) {
    let Some(announced) = Announced::new(guild_id, event) else {
        return;
    };
    tokio::spawn(async move {
        let mut waits = BEFORE_RETRIES.into_iter();
        loop {
            let told = super::try_sending("events/announce", &announced, LONGEST_WAIT).await;
            let Err(unanswered) = told else {
                return;
            };
            let Some(wait) = waits.next().filter(|_| unanswered.is_absent) else {
                let why = unanswered.why;
                tracing::warn!(event = %announced.event, why, "événement non annoncé au bot");
                return;
            };
            tokio::time::sleep(wait).await;
        }
    });
}
