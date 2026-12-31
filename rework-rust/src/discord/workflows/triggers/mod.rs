//! What each trigger gives to the graph it starts, by port. Nothing when the event can't be
//! used, a member who left meanwhile or a channel gone: the automation then doesn't start.
//!
//! The ports are those of `guild_workflows::graph::catalog`.
// Bot: workflowService.ts, `buildTriggerOutputs`.
mod community;
mod economy;
mod events;
mod games;
mod happened;
mod members;
mod messages;
mod moderation;
mod staff;
mod structure;
mod tickets;
mod voice;

use runique::prelude::serde_json::{Value, json};

use crate::effects::Around;
use guild_workflows::effects::Outputs;
use happened::Happened;

/// What the trigger `kind` gives for an event that carries `payload`.
pub async fn outputs_of(around: &Around<'_>, kind: &str, payload: &Value) -> Option<Outputs> {
    let it = &Happened { around, payload };
    let given = match kind {
        "OnMemberJoin" | "OnMemberBirthday" => members::alone(it).await,
        "OnMemberLeave" => members::left(it).await,
        "OnMemberInvited" => members::invited(it).await,
        "OnMemberTenure" | "OnMemberInactive" => members::after_days(it).await,
        "OnMemberBoost" | "OnMemberUnboost" => members::boost(it).await,
        "OnMemberTimedOut" => members::timed_out(it).await,
        "OnNicknameChanged" => members::renamed(it).await,
        "OnServerTagChanged" => members::tag_changed(it).await,
        "OnRoleAdded" | "OnRoleRemoved" => members::role_changed(it).await,
        "OnMessageMilestone" => members::messages_counted(it).await,
        "OnVoiceMilestone" => members::voice_counted(it).await,
        "OnLevelUp" => members::level_up(it).await,

        "OnMessageSend" => messages::sent(it).await,
        "OnMessageEdit" => messages::edited(it).await,
        "OnMessageDelete" => messages::deleted(it).await,
        "OnMessagePinned" => messages::pinned(it).await,
        "OnReactionAdd" | "OnReactionRemove" => messages::reaction(it).await,
        "OnReactionMilestone" => messages::reactions_counted(it).await,
        "OnButtonClick" => messages::button(it).await,

        "OnVoiceJoin" | "OnTempVoiceCreated" => voice::joined(it).await,
        "OnVoiceLeave" => voice::left(it).await,
        "OnVoiceMove" => voice::moved(it).await,

        "OnChannelCreated" => structure::channel_made(it).await,
        "OnChannelDeleted" => structure::channel_gone(it),
        "OnRoleCreated" => structure::role_made(it).await,
        "OnRoleDeleted" => structure::role_gone(it),
        "OnThreadCreated" => structure::thread_made(it).await,
        "OnInviteCreated" => structure::invitation_made(it).await,
        "OnChannelHealthAlert" => structure::health(it).await,

        "OnSanctionApplied" => moderation::sanction(it).await,
        "OnSanctionRevoked" => moderation::sanction_lifted(it).await,
        "OnAutoModTriggered" => moderation::automod(it).await,
        "OnAegisAlert" => moderation::aegis(it).await,
        "OnVerificationPassed" => moderation::verified(it).await,
        "OnBanAppealSubmitted" => Some(moderation::appeal_sent(it).await),
        "OnBanAppealDecided" => Some(moderation::appeal_decided(it).await),

        "OnTicketCreated" => tickets::created(it).await,
        "OnTicketMessage" => tickets::message(it).await,
        "OnTicketClaimed" | "OnTicketUnclaimed" => Some(tickets::handled(it, "staff").await),
        "OnTicketReopened" => Some(tickets::handled(it, "reopenedBy").await),
        "OnTicketClosed" => Some(tickets::closed(it).await),
        "OnTicketRated" => tickets::rated(it).await,

        "OnFormSubmitted" => Some(community::form(it).await),
        "OnSuggestionCreated" => community::suggestion(it).await,
        "OnSuggestionThresholdReached" => Some(community::suggestion_voted(it).await),
        "OnSuggestionResolved" => Some(community::suggestion_resolved(it).await),
        "OnStarboardFeatured" => Some(community::starred(it).await),
        "OnStarboardRemoved" => Some(community::unstarred(it).await),
        "OnConfessionPosted" => Some(community::confession(it).await),
        "OnReputationGiven" => community::reputation(it, ["giver", "receiver"]).await,
        "OnReputationReceived" => community::reputation(it, ["receiver", "giver"]).await,
        "OnReputationMilestone" => community::reputation_counted(it).await,
        "OnStreamStarted" => Some(community::stream_started(it)),
        "OnStreamEnded" => Some(community::stream_ended(it)),

        // Nobody is concerned: only the server, always at hand, feeds the graph.
        "OnSchedule" => Some(json!({})),
        "OnGiveawayEntry" => events::giveaway_entry(it).await,
        "OnGiveawayWinner" => events::giveaway_winner(it).await,
        "OnGiveawayEnded" => Some(events::giveaway_ended(it)),
        "OnLotteryTicketsBought" => events::lottery_tickets(it).await,
        "OnLotteryWinner" => events::lottery_winner(it).await,
        "OnSeasonStarted" => Some(events::season_started(it)),
        "OnSeasonEnded" => events::season_ended(it).await,
        "OnTournamentStarted" => Some(events::tournament_started(it)),
        "OnTournamentMatchPlayed" => events::tournament_match(it).await,
        "OnTournamentFinished" => events::tournament_finished(it).await,
        "OnEventRegistered" => events::registered(it).await,
        "OnEventPublished" => Some(events::published(it).await),

        "OnShopPurchase" => economy::purchase(it).await,
        "OnShopOrderRefused" => economy::order_refused(it).await,
        "OnBetResolved" => economy::bet_won(it).await,
        "OnBetRefunded" => Some(economy::bet_refunded(it)),
        "OnClanDebtOpened" => economy::debt_opened(it).await,
        "OnClanDebtCleared" => economy::debt_cleared(it).await,
        "OnQuestCompleted" => economy::quest(it).await,
        "OnDropClaimed" => economy::drop_claimed(it).await,

        "OnFunGameWon" => games::fun_game(it).await,
        "OnCountingMilestone" => games::counting(it, "after").await,
        "OnCountingBroken" => games::counting(it, "count").await,
        "OnRaidFinished" => games::raid(it).await,
        "OnDungeonCleared" => games::dungeon(it).await,
        "OnFishCaught" => games::fish(it).await,
        "OnTowerClimbed" => games::tower(it).await,
        "OnCampaignChapter" => games::chapter(it).await,
        "OnGuildBuildingBuilt" => games::building(it).await,
        "OnArenaDuel" => games::duel(it).await,

        "OnCandidatureAccepted" => staff::hired(it).await,
        "OnCandidatureRejected" => staff::turned_down(it).await,
        "OnStaffAbsenceApproved" => staff::absence(it).await,
        "OnStaffAbsenceEnded" => staff::absence_over(it).await,
        "OnStaffTaskCompleted" => Some(staff::task_done(it).await),
        _ => None,
    };
    match given {
        Some(Value::Object(outputs)) => Some(outputs),
        _ => None,
    }
}
