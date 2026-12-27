// Generated from `packages/shared/src/workflow/library.ts` by `scripts/workflow_from_shared.mjs`: do not edit.
import * as T from 'kotbo/workflow-texts';
/**
 * Bibliothèque humaine - comment une automatisation se dit en français.
 *
 * Le catalogue de nœuds (`catalog.ts`) décrit ce que le moteur sait faire, en
 * termes de ports et de types. Cette bibliothèque décrit comment on le
 * *formule* : chaque déclencheur, action et condition y est une phrase à trous,
 * les trous étant des champs à remplir.
 *
 * L'éditeur ne fait rien d'autre que rendre ces phrases et laisser combler les
 * trous : il n'a aucune connaissance des ports, ce qui garantit qu'aucun jargon
 * de graphe ne remonte à l'écran.
 */

import { getNodeDef, normalizeButtonKey } from './catalog.js';

// ============================================================================
// CONTEXTE DISPONIBLE
// ============================================================================

/** Une valeur que le déclencheur met à disposition des étapes suivantes. */

/**
 * Nœud d'accès aux propriétés d'une entité.
 *
 * C'est ce qui permet d'exposer `member.accountAgeDays` sans que l'utilisateur
 * n'ait jamais à poser un nœud « Infos du membre » : la compilation l'insère.
 */
export const INFO_NODES                                                                 = {
  Member: { node: 'MemberInfo', input: 'member' },
  Message: { node: 'MessageInfo', input: 'message' },
  Channel: { node: 'ChannelInfo', input: 'channel' },
};

/**
 * Fréquence de déclenchement pour le membre, proposée seulement quand le
 * déclencheur en fournit un : sans membre, elle vaudrait toujours zéro.
 */
const RUN_TOKENS                 = (getNodeDef('RunInfo')?.outputs ?? []).map((port) => ({
  path: `run.${port.id}`,
  label: `${T.RUN_TOKENS_LABEL} › ${port.label}`,
  type: port.type,
  root: false,
}));

/** Classements du serveur, disponibles quel que soit le déclencheur. */
const RANKING_TOKENS                 = (getNodeDef('RankingInfo')?.outputs ?? []).map((port) => ({
  path: `ranking.${port.id}`,
  label: `${T.RANKING_TOKENS_LABEL} › ${port.label}`,
  type: port.type,
  root: false,
}));

/** Propriétés du serveur, disponibles quel que soit le déclencheur. */
const GUILD_TOKENS                 = (getNodeDef('GuildInfo')?.outputs ?? []).map((port) => ({
  path: `guild.${port.id}`,
  label: `${T.GUILD_TOKENS_LABEL} › ${port.label}`,
  type: port.type,
  root: false,
}));

/**
 * Tout ce qu'un déclencheur rend accessible, entités et propriétés comprises.
 *
 * La liste est dérivée du catalogue plutôt qu'écrite à la main : ajouter une
 * sortie à un déclencheur suffit à la rendre disponible dans l'éditeur, les
 * textes et les conditions.
 */
export function contextTokens(triggerType        )                 {
  const def = getNodeDef(triggerType);
  if (!def || def.category !== 'trigger') return [...GUILD_TOKENS, ...RANKING_TOKENS];

  const tokens                 = [];

  for (const port of def.outputs) {
    if (port.type === 'Exec') continue;

    tokens.push({ path: port.id, label: port.label, type: port.type, root: true });

    const info = INFO_NODES[port.type];
    if (!info) continue;

    for (const property of getNodeDef(info.node)?.outputs ?? []) {
      tokens.push({
        path: `${port.id}.${property.id}`,
        label: `${port.label} › ${property.label}`,
        type: property.type,
        root: false,
      });
    }
  }

  const hasMember = def.outputs.some((port) => port.type === 'Member');
  return [...tokens, ...(hasMember ? RUN_TOKENS : []), ...GUILD_TOKENS, ...RANKING_TOKENS];
}

export function findToken(triggerType        , path        )                           {
  return contextTokens(triggerType).find((token) => token.path === path);
}

/** Jetons compatibles avec un type de champ donné. */
export function tokensOfType(triggerType        , type              )                 {
  return contextTokens(triggerType).filter((token) => token.type === type);
}

// ============================================================================
// DÉCLENCHEURS
// ============================================================================

export const TRIGGER_GROUP_LABELS                               = {
  members: T.TRIGGER_GROUP_LABELS_MEMBERS,
  messages: T.TRIGGER_GROUP_LABELS_MESSAGES,
  voice: T.TRIGGER_GROUP_LABELS_VOICE,
  moderation: T.TRIGGER_GROUP_LABELS_MODERATION,
  support: T.TRIGGER_GROUP_LABELS_SUPPORT,
  feedback: T.TRIGGER_GROUP_LABELS_FEEDBACK,
  schedule: T.TRIGGER_GROUP_LABELS_SCHEDULE,
  community: T.TRIGGER_GROUP_LABELS_COMMUNITY,
  giveaways: T.TRIGGER_GROUP_LABELS_GIVEAWAYS,
  tournaments: T.TRIGGER_GROUP_LABELS_TOURNAMENTS,
  events: T.TRIGGER_GROUP_LABELS_EVENTS,
  shop: T.TRIGGER_GROUP_LABELS_SHOP,
  staff: T.TRIGGER_GROUP_LABELS_STAFF,
  streams: T.TRIGGER_GROUP_LABELS_STREAMS,
  fun: T.TRIGGER_GROUP_LABELS_FUN,
  server: T.TRIGGER_GROUP_LABELS_SERVER,
};

export const TRIGGER_LIBRARY                        = [
  {
    type: 'OnMemberJoin',
    sentence: T.TRIGGER_ON_MEMBER_JOIN_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_JOIN_SHORT,
    group: 'members',
    icon: 'User',
    example: T.TRIGGER_ON_MEMBER_JOIN_EXAMPLE,
  },
  {
    type: 'OnMemberLeave',
    sentence: T.TRIGGER_ON_MEMBER_LEAVE_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_LEAVE_SHORT,
    group: 'members',
    icon: 'UserCross',
    example: T.TRIGGER_ON_MEMBER_LEAVE_EXAMPLE,
  },
  {
    type: 'OnRoleAdded',
    sentence: T.TRIGGER_ON_ROLE_ADDED_SENTENCE,
    short: T.TRIGGER_ON_ROLE_ADDED_SHORT,
    group: 'members',
    icon: 'Shield',
    example: T.TRIGGER_ON_ROLE_ADDED_EXAMPLE,
  },
  {
    type: 'OnRoleRemoved',
    sentence: T.TRIGGER_ON_ROLE_REMOVED_SENTENCE,
    short: T.TRIGGER_ON_ROLE_REMOVED_SHORT,
    group: 'members',
    icon: 'Shield',
    example: T.TRIGGER_ON_ROLE_REMOVED_EXAMPLE,
  },
  {
    type: 'OnLevelUp',
    sentence: T.TRIGGER_ON_LEVEL_UP_SENTENCE,
    short: T.TRIGGER_ON_LEVEL_UP_SHORT,
    group: 'members',
    icon: 'Sparkles',
    example: T.TRIGGER_ON_LEVEL_UP_EXAMPLE,
  },
  {
    type: 'OnMemberBirthday',
    sentence: T.TRIGGER_ON_MEMBER_BIRTHDAY_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_BIRTHDAY_SHORT,
    group: 'members',
    icon: 'Gift',
    example: T.TRIGGER_ON_MEMBER_BIRTHDAY_EXAMPLE,
  },
  {
    type: 'OnStarboardFeatured',
    sentence: T.TRIGGER_ON_STARBOARD_FEATURED_SENTENCE,
    short: T.TRIGGER_ON_STARBOARD_FEATURED_SHORT,
    group: 'members',
    icon: 'Star',
    example: T.TRIGGER_ON_STARBOARD_FEATURED_EXAMPLE,
  },
  {
    type: 'OnStarboardRemoved',
    sentence: T.TRIGGER_ON_STARBOARD_REMOVED_SENTENCE,
    short: T.TRIGGER_ON_STARBOARD_REMOVED_SHORT,
    group: 'members',
    icon: 'Star',
    example: T.TRIGGER_ON_STARBOARD_REMOVED_EXAMPLE,
  },
  {
    type: 'OnReputationGiven',
    sentence: T.TRIGGER_ON_REPUTATION_GIVEN_SENTENCE,
    short: T.TRIGGER_ON_REPUTATION_GIVEN_SHORT,
    group: 'members',
    icon: 'Heart',
    example: T.TRIGGER_ON_REPUTATION_GIVEN_EXAMPLE,
  },
  {
    type: 'OnReputationReceived',
    sentence: T.TRIGGER_ON_REPUTATION_RECEIVED_SENTENCE,
    short: T.TRIGGER_ON_REPUTATION_RECEIVED_SHORT,
    group: 'members',
    icon: 'Star',
    example: T.TRIGGER_ON_REPUTATION_RECEIVED_EXAMPLE,
  },
  {
    type: 'OnReputationMilestone',
    sentence: T.TRIGGER_ON_REPUTATION_MILESTONE_SENTENCE,
    short: T.TRIGGER_ON_REPUTATION_MILESTONE_SHORT,
    group: 'community',
    icon: 'Heart',
    example: T.TRIGGER_ON_REPUTATION_MILESTONE_EXAMPLE,
  },
  {
    type: 'OnMemberInvited',
    sentence: T.TRIGGER_ON_MEMBER_INVITED_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_INVITED_SHORT,
    group: 'members',
    icon: 'UserPlus',
    example: T.TRIGGER_ON_MEMBER_INVITED_EXAMPLE,
  },
  {
    type: 'OnInviteCreated',
    sentence: T.TRIGGER_ON_INVITE_CREATED_SENTENCE,
    short: T.TRIGGER_ON_INVITE_CREATED_SHORT,
    group: 'members',
    icon: 'Send',
    example: T.TRIGGER_ON_INVITE_CREATED_EXAMPLE,
  },
  {
    type: 'OnNicknameChanged',
    sentence: T.TRIGGER_ON_NICKNAME_CHANGED_SENTENCE,
    short: T.TRIGGER_ON_NICKNAME_CHANGED_SHORT,
    group: 'members',
    icon: 'Pen',
    example: T.TRIGGER_ON_NICKNAME_CHANGED_EXAMPLE,
  },
  {
    type: 'OnServerTagChanged',
    sentence: T.TRIGGER_ON_SERVER_TAG_CHANGED_SENTENCE,
    short: T.TRIGGER_ON_SERVER_TAG_CHANGED_SHORT,
    group: 'members',
    icon: 'Tag',
    example: T.TRIGGER_ON_SERVER_TAG_CHANGED_EXAMPLE,
  },
  {
    type: 'OnMemberBoost',
    sentence: T.TRIGGER_ON_MEMBER_BOOST_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_BOOST_SHORT,
    group: 'members',
    icon: 'Sparkles',
    example: T.TRIGGER_ON_MEMBER_BOOST_EXAMPLE,
  },
  {
    type: 'OnMemberUnboost',
    sentence: T.TRIGGER_ON_MEMBER_UNBOOST_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_UNBOOST_SHORT,
    group: 'members',
    icon: 'Sparkles',
    example: T.TRIGGER_ON_MEMBER_UNBOOST_EXAMPLE,
  },
  {
    type: 'OnMemberTenure',
    sentence: T.TRIGGER_ON_MEMBER_TENURE_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_TENURE_SHORT,
    group: 'members',
    icon: 'Trophy',
    example: T.TRIGGER_ON_MEMBER_TENURE_EXAMPLE,
  },
  {
    type: 'OnMemberInactive',
    sentence: T.TRIGGER_ON_MEMBER_INACTIVE_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_INACTIVE_SHORT,
    group: 'members',
    icon: 'Clock',
    example: T.TRIGGER_ON_MEMBER_INACTIVE_EXAMPLE,
  },
  {
    type: 'OnMessageMilestone',
    sentence: T.TRIGGER_ON_MESSAGE_MILESTONE_SENTENCE,
    short: T.TRIGGER_ON_MESSAGE_MILESTONE_SHORT,
    group: 'members',
    icon: 'TextBubble',
    example: T.TRIGGER_ON_MESSAGE_MILESTONE_EXAMPLE,
  },
  {
    type: 'OnMessageSend',
    sentence: T.TRIGGER_ON_MESSAGE_SEND_SENTENCE,
    short: T.TRIGGER_ON_MESSAGE_SEND_SHORT,
    group: 'messages',
    icon: 'MessageSquare',
    example: T.TRIGGER_ON_MESSAGE_SEND_EXAMPLE,
  },
  {
    type: 'OnReactionAdd',
    sentence: T.TRIGGER_ON_REACTION_ADD_SENTENCE,
    short: T.TRIGGER_ON_REACTION_ADD_SHORT,
    group: 'messages',
    icon: 'Sparkles',
    example: T.TRIGGER_ON_REACTION_ADD_EXAMPLE,
  },
  {
    type: 'OnReactionRemove',
    sentence: T.TRIGGER_ON_REACTION_REMOVE_SENTENCE,
    short: T.TRIGGER_ON_REACTION_REMOVE_SHORT,
    group: 'messages',
    icon: 'Sparkles',
    example: T.TRIGGER_ON_REACTION_REMOVE_EXAMPLE,
  },
  {
    type: 'OnReactionMilestone',
    sentence: T.TRIGGER_ON_REACTION_MILESTONE_SENTENCE,
    short: T.TRIGGER_ON_REACTION_MILESTONE_SHORT,
    group: 'messages',
    icon: 'Star',
    example: T.TRIGGER_ON_REACTION_MILESTONE_EXAMPLE,
  },
  {
    type: 'OnButtonClick',
    sentence: T.TRIGGER_ON_BUTTON_CLICK_SENTENCE,
    short: T.TRIGGER_ON_BUTTON_CLICK_SHORT,
    group: 'messages',
    icon: 'Plus',
    example: T.TRIGGER_ON_BUTTON_CLICK_EXAMPLE,
  },
  {
    type: 'OnMessageEdit',
    sentence: T.TRIGGER_ON_MESSAGE_EDIT_SENTENCE,
    short: T.TRIGGER_ON_MESSAGE_EDIT_SHORT,
    group: 'messages',
    icon: 'Pen',
    example: T.TRIGGER_ON_MESSAGE_EDIT_EXAMPLE,
  },
  {
    type: 'OnMessagePinned',
    sentence: T.TRIGGER_ON_MESSAGE_PINNED_SENTENCE,
    short: T.TRIGGER_ON_MESSAGE_PINNED_SHORT,
    group: 'messages',
    icon: 'Pin',
    example: T.TRIGGER_ON_MESSAGE_PINNED_EXAMPLE,
  },
  {
    type: 'OnThreadCreated',
    sentence: T.TRIGGER_ON_THREAD_CREATED_SENTENCE,
    short: T.TRIGGER_ON_THREAD_CREATED_SHORT,
    group: 'messages',
    icon: 'TextBubble',
    example: T.TRIGGER_ON_THREAD_CREATED_EXAMPLE,
  },
  {
    type: 'OnVoiceJoin',
    sentence: T.TRIGGER_ON_VOICE_JOIN_SENTENCE,
    short: T.TRIGGER_ON_VOICE_JOIN_SHORT,
    group: 'voice',
    icon: 'Mic',
    example: T.TRIGGER_ON_VOICE_JOIN_EXAMPLE,
  },
  {
    type: 'OnVoiceLeave',
    sentence: T.TRIGGER_ON_VOICE_LEAVE_SENTENCE,
    short: T.TRIGGER_ON_VOICE_LEAVE_SHORT,
    group: 'voice',
    icon: 'Mic',
    example: T.TRIGGER_ON_VOICE_LEAVE_EXAMPLE,
  },
  {
    type: 'OnVoiceMilestone',
    sentence: T.TRIGGER_ON_VOICE_MILESTONE_SENTENCE,
    short: T.TRIGGER_ON_VOICE_MILESTONE_SHORT,
    group: 'voice',
    icon: 'Mic',
    example: T.TRIGGER_ON_VOICE_MILESTONE_EXAMPLE,
  },
  {
    type: 'OnTempVoiceCreated',
    sentence: T.TRIGGER_ON_TEMP_VOICE_CREATED_SENTENCE,
    short: T.TRIGGER_ON_TEMP_VOICE_CREATED_SHORT,
    group: 'voice',
    icon: 'Mic',
    example: T.TRIGGER_ON_TEMP_VOICE_CREATED_EXAMPLE,
  },
  {
    type: 'OnVoiceMove',
    sentence: T.TRIGGER_ON_VOICE_MOVE_SENTENCE,
    short: T.TRIGGER_ON_VOICE_MOVE_SHORT,
    group: 'voice',
    icon: 'Mic',
    example: T.TRIGGER_ON_VOICE_MOVE_EXAMPLE,
  },
  {
    type: 'OnSanctionApplied',
    sentence: T.TRIGGER_ON_SANCTION_APPLIED_SENTENCE,
    short: T.TRIGGER_ON_SANCTION_APPLIED_SHORT,
    group: 'moderation',
    icon: 'AlertTriangle',
    example: T.TRIGGER_ON_SANCTION_APPLIED_EXAMPLE,
  },
  {
    type: 'OnSchedule',
    sentence: T.TRIGGER_ON_SCHEDULE_SENTENCE,
    short: T.TRIGGER_ON_SCHEDULE_SHORT,
    group: 'schedule',
    icon: 'Clock',
    example: T.TRIGGER_ON_SCHEDULE_EXAMPLE,
  },
  {
    type: 'OnTicketCreated',
    sentence: T.TRIGGER_ON_TICKET_CREATED_SENTENCE,
    short: T.TRIGGER_ON_TICKET_CREATED_SHORT,
    group: 'support',
    icon: 'TextBubble',
    example: T.TRIGGER_ON_TICKET_CREATED_EXAMPLE,
  },
  {
    type: 'OnTicketClosed',
    sentence: T.TRIGGER_ON_TICKET_CLOSED_SENTENCE,
    short: T.TRIGGER_ON_TICKET_CLOSED_SHORT,
    group: 'support',
    icon: 'TextBubble',
    example: T.TRIGGER_ON_TICKET_CLOSED_EXAMPLE,
  },
  {
    type: 'OnTicketMessage',
    sentence: T.TRIGGER_ON_TICKET_MESSAGE_SENTENCE,
    short: T.TRIGGER_ON_TICKET_MESSAGE_SHORT,
    group: 'support',
    icon: 'MessageSquare',
    example: T.TRIGGER_ON_TICKET_MESSAGE_EXAMPLE,
  },
  {
    type: 'OnTicketClaimed',
    sentence: T.TRIGGER_ON_TICKET_CLAIMED_SENTENCE,
    short: T.TRIGGER_ON_TICKET_CLAIMED_SHORT,
    group: 'support',
    icon: 'User',
    example: T.TRIGGER_ON_TICKET_CLAIMED_EXAMPLE,
  },
  {
    type: 'OnTicketUnclaimed',
    sentence: T.TRIGGER_ON_TICKET_UNCLAIMED_SENTENCE,
    short: T.TRIGGER_ON_TICKET_UNCLAIMED_SHORT,
    group: 'support',
    icon: 'User',
    example: T.TRIGGER_ON_TICKET_UNCLAIMED_EXAMPLE,
  },
  {
    type: 'OnTicketReopened',
    sentence: T.TRIGGER_ON_TICKET_REOPENED_SENTENCE,
    short: T.TRIGGER_ON_TICKET_REOPENED_SHORT,
    group: 'support',
    icon: 'Paper',
    example: T.TRIGGER_ON_TICKET_REOPENED_EXAMPLE,
  },
  {
    type: 'OnTicketRated',
    sentence: T.TRIGGER_ON_TICKET_RATED_SENTENCE,
    short: T.TRIGGER_ON_TICKET_RATED_SHORT,
    group: 'support',
    icon: 'Trophy',
    example: T.TRIGGER_ON_TICKET_RATED_EXAMPLE,
  },
  {
    type: 'OnFormSubmitted',
    sentence: T.TRIGGER_ON_FORM_SUBMITTED_SENTENCE,
    short: T.TRIGGER_ON_FORM_SUBMITTED_SHORT,
    group: 'feedback',
    icon: 'FileText',
    example: T.TRIGGER_ON_FORM_SUBMITTED_EXAMPLE,
  },
  {
    type: 'OnSuggestionCreated',
    sentence: T.TRIGGER_ON_SUGGESTION_CREATED_SENTENCE,
    short: T.TRIGGER_ON_SUGGESTION_CREATED_SHORT,
    group: 'feedback',
    icon: 'Paper',
    example: T.TRIGGER_ON_SUGGESTION_CREATED_EXAMPLE,
  },
  {
    type: 'OnSuggestionResolved',
    sentence: T.TRIGGER_ON_SUGGESTION_RESOLVED_SENTENCE,
    short: T.TRIGGER_ON_SUGGESTION_RESOLVED_SHORT,
    group: 'feedback',
    icon: 'Paper',
    example: T.TRIGGER_ON_SUGGESTION_RESOLVED_EXAMPLE,
  },
  {
    type: 'OnSuggestionThresholdReached',
    sentence: T.TRIGGER_ON_SUGGESTION_THRESHOLD_REACHED_SENTENCE,
    short: T.TRIGGER_ON_SUGGESTION_THRESHOLD_REACHED_SHORT,
    group: 'feedback',
    icon: 'Paper',
    example: T.TRIGGER_ON_SUGGESTION_THRESHOLD_REACHED_EXAMPLE,
  },
  {
    type: 'OnBetResolved',
    sentence: T.TRIGGER_ON_BET_RESOLVED_SENTENCE,
    short: T.TRIGGER_ON_BET_RESOLVED_SHORT,
    group: 'community',
    icon: 'Coins',
    example: T.TRIGGER_ON_BET_RESOLVED_EXAMPLE,
  },
  {
    type: 'OnBetRefunded',
    sentence: T.TRIGGER_ON_BET_REFUNDED_SENTENCE,
    short: T.TRIGGER_ON_BET_REFUNDED_SHORT,
    group: 'community',
    icon: 'Coins',
    example: T.TRIGGER_ON_BET_REFUNDED_EXAMPLE,
  },
  {
    type: 'OnClanDebtOpened',
    sentence: T.TRIGGER_ON_CLAN_DEBT_OPENED_SENTENCE,
    short: T.TRIGGER_ON_CLAN_DEBT_OPENED_SHORT,
    group: 'community',
    icon: 'AlertTriangle',
    example: T.TRIGGER_ON_CLAN_DEBT_OPENED_EXAMPLE,
  },
  {
    type: 'OnClanDebtCleared',
    sentence: T.TRIGGER_ON_CLAN_DEBT_CLEARED_SENTENCE,
    short: T.TRIGGER_ON_CLAN_DEBT_CLEARED_SHORT,
    group: 'community',
    icon: 'Sparkles',
    example: T.TRIGGER_ON_CLAN_DEBT_CLEARED_EXAMPLE,
  },
  {
    type: 'OnGiveawayEntry',
    sentence: T.TRIGGER_ON_GIVEAWAY_ENTRY_SENTENCE,
    short: T.TRIGGER_ON_GIVEAWAY_ENTRY_SHORT,
    group: 'giveaways',
    icon: 'Gift',
    example: T.TRIGGER_ON_GIVEAWAY_ENTRY_EXAMPLE,
  },
  {
    type: 'OnGiveawayWinner',
    sentence: T.TRIGGER_ON_GIVEAWAY_WINNER_SENTENCE,
    short: T.TRIGGER_ON_GIVEAWAY_WINNER_SHORT,
    group: 'giveaways',
    icon: 'Trophy',
    example: T.TRIGGER_ON_GIVEAWAY_WINNER_EXAMPLE,
  },
  {
    type: 'OnGiveawayEnded',
    sentence: T.TRIGGER_ON_GIVEAWAY_ENDED_SENTENCE,
    short: T.TRIGGER_ON_GIVEAWAY_ENDED_SHORT,
    group: 'giveaways',
    icon: 'Gift',
    example: T.TRIGGER_ON_GIVEAWAY_ENDED_EXAMPLE,
  },
  {
    type: 'OnDropClaimed',
    sentence: T.TRIGGER_ON_DROP_CLAIMED_SENTENCE,
    short: T.TRIGGER_ON_DROP_CLAIMED_SHORT,
    group: 'giveaways',
    icon: 'Gift',
    example: T.TRIGGER_ON_DROP_CLAIMED_EXAMPLE,
  },
  {
    type: 'OnQuestCompleted',
    sentence: T.TRIGGER_ON_QUEST_COMPLETED_SENTENCE,
    short: T.TRIGGER_ON_QUEST_COMPLETED_SHORT,
    group: 'community',
    icon: 'Trophy',
    example: T.TRIGGER_ON_QUEST_COMPLETED_EXAMPLE,
  },
  {
    type: 'OnRaidFinished',
    sentence: T.TRIGGER_ON_RAID_FINISHED_SENTENCE,
    short: T.TRIGGER_ON_RAID_FINISHED_SHORT,
    group: 'community',
    icon: 'Swords',
    example: T.TRIGGER_ON_RAID_FINISHED_EXAMPLE,
  },
  {
    type: 'OnDungeonCleared',
    sentence: T.TRIGGER_ON_DUNGEON_CLEARED_SENTENCE,
    short: T.TRIGGER_ON_DUNGEON_CLEARED_SHORT,
    group: 'community',
    icon: 'Trophy',
    example: T.TRIGGER_ON_DUNGEON_CLEARED_EXAMPLE,
  },
  {
    type: 'OnFishCaught',
    sentence: T.TRIGGER_ON_FISH_CAUGHT_SENTENCE,
    short: T.TRIGGER_ON_FISH_CAUGHT_SHORT,
    group: 'community',
    icon: 'Star',
    example: T.TRIGGER_ON_FISH_CAUGHT_EXAMPLE,
  },
  {
    type: 'OnTowerClimbed',
    sentence: T.TRIGGER_ON_TOWER_CLIMBED_SENTENCE,
    short: T.TRIGGER_ON_TOWER_CLIMBED_SHORT,
    group: 'community',
    icon: 'Trophy',
    example: T.TRIGGER_ON_TOWER_CLIMBED_EXAMPLE,
  },
  {
    type: 'OnCampaignChapter',
    sentence: T.TRIGGER_ON_CAMPAIGN_CHAPTER_SENTENCE,
    short: T.TRIGGER_ON_CAMPAIGN_CHAPTER_SHORT,
    group: 'community',
    icon: 'Paper',
    example: T.TRIGGER_ON_CAMPAIGN_CHAPTER_EXAMPLE,
  },
  {
    type: 'OnGuildBuildingBuilt',
    sentence: T.TRIGGER_ON_GUILD_BUILDING_BUILT_SENTENCE,
    short: T.TRIGGER_ON_GUILD_BUILDING_BUILT_SHORT,
    group: 'community',
    icon: 'Plus',
    example: T.TRIGGER_ON_GUILD_BUILDING_BUILT_EXAMPLE,
  },
  {
    type: 'OnArenaDuel',
    sentence: T.TRIGGER_ON_ARENA_DUEL_SENTENCE,
    short: T.TRIGGER_ON_ARENA_DUEL_SHORT,
    group: 'community',
    icon: 'Swords',
    example: T.TRIGGER_ON_ARENA_DUEL_EXAMPLE,
  },
  {
    type: 'OnSeasonStarted',
    sentence: T.TRIGGER_ON_SEASON_STARTED_SENTENCE,
    short: T.TRIGGER_ON_SEASON_STARTED_SHORT,
    group: 'community',
    icon: 'Flag',
    example: T.TRIGGER_ON_SEASON_STARTED_EXAMPLE,
  },
  {
    type: 'OnTournamentStarted',
    sentence: T.TRIGGER_ON_TOURNAMENT_STARTED_SENTENCE,
    short: T.TRIGGER_ON_TOURNAMENT_STARTED_SHORT,
    group: 'tournaments',
    icon: 'Flag',
    example: T.TRIGGER_ON_TOURNAMENT_STARTED_EXAMPLE,
  },
  {
    type: 'OnTournamentMatchPlayed',
    sentence: T.TRIGGER_ON_TOURNAMENT_MATCH_PLAYED_SENTENCE,
    short: T.TRIGGER_ON_TOURNAMENT_MATCH_PLAYED_SHORT,
    group: 'tournaments',
    icon: 'Trophy',
    example: T.TRIGGER_ON_TOURNAMENT_MATCH_PLAYED_EXAMPLE,
  },
  {
    type: 'OnTournamentFinished',
    sentence: T.TRIGGER_ON_TOURNAMENT_FINISHED_SENTENCE,
    short: T.TRIGGER_ON_TOURNAMENT_FINISHED_SHORT,
    group: 'tournaments',
    icon: 'Trophy',
    example: T.TRIGGER_ON_TOURNAMENT_FINISHED_EXAMPLE,
  },
  {
    type: 'OnSeasonEnded',
    sentence: T.TRIGGER_ON_SEASON_ENDED_SENTENCE,
    short: T.TRIGGER_ON_SEASON_ENDED_SHORT,
    group: 'community',
    icon: 'Trophy',
    example: T.TRIGGER_ON_SEASON_ENDED_EXAMPLE,
  },
  {
    type: 'OnFunGameWon',
    sentence: T.TRIGGER_ON_FUN_GAME_WON_SENTENCE,
    short: T.TRIGGER_ON_FUN_GAME_WON_SHORT,
    group: 'fun',
    icon: 'Trophy',
    example: T.TRIGGER_ON_FUN_GAME_WON_EXAMPLE,
  },
  {
    type: 'OnCountingMilestone',
    sentence: T.TRIGGER_ON_COUNTING_MILESTONE_SENTENCE,
    short: T.TRIGGER_ON_COUNTING_MILESTONE_SHORT,
    group: 'fun',
    icon: 'Trophy',
    example: T.TRIGGER_ON_COUNTING_MILESTONE_EXAMPLE,
  },
  {
    type: 'OnCountingBroken',
    sentence: T.TRIGGER_ON_COUNTING_BROKEN_SENTENCE,
    short: T.TRIGGER_ON_COUNTING_BROKEN_SHORT,
    group: 'fun',
    icon: 'AlertTriangle',
    example: T.TRIGGER_ON_COUNTING_BROKEN_EXAMPLE,
  },
  {
    type: 'OnConfessionPosted',
    sentence: T.TRIGGER_ON_CONFESSION_POSTED_SENTENCE,
    short: T.TRIGGER_ON_CONFESSION_POSTED_SHORT,
    group: 'fun',
    icon: 'TextBubble',
    example: T.TRIGGER_ON_CONFESSION_POSTED_EXAMPLE,
  },
  {
    type: 'OnMessageDelete',
    sentence: T.TRIGGER_ON_MESSAGE_DELETE_SENTENCE,
    short: T.TRIGGER_ON_MESSAGE_DELETE_SHORT,
    group: 'messages',
    icon: 'Trash',
    example: T.TRIGGER_ON_MESSAGE_DELETE_EXAMPLE,
  },
  {
    type: 'OnAutoModTriggered',
    sentence: T.TRIGGER_ON_AUTO_MOD_TRIGGERED_SENTENCE,
    short: T.TRIGGER_ON_AUTO_MOD_TRIGGERED_SHORT,
    group: 'moderation',
    icon: 'Shield',
    example: T.TRIGGER_ON_AUTO_MOD_TRIGGERED_EXAMPLE,
  },
  {
    type: 'OnAegisAlert',
    sentence: T.TRIGGER_ON_AEGIS_ALERT_SENTENCE,
    short: T.TRIGGER_ON_AEGIS_ALERT_SHORT,
    group: 'moderation',
    icon: 'Shield',
    example: T.TRIGGER_ON_AEGIS_ALERT_EXAMPLE,
  },
  {
    type: 'OnVerificationPassed',
    sentence: T.TRIGGER_ON_VERIFICATION_PASSED_SENTENCE,
    short: T.TRIGGER_ON_VERIFICATION_PASSED_SHORT,
    group: 'moderation',
    icon: 'Shield',
    example: T.TRIGGER_ON_VERIFICATION_PASSED_EXAMPLE,
  },
  {
    type: 'OnSanctionRevoked',
    sentence: T.TRIGGER_ON_SANCTION_REVOKED_SENTENCE,
    short: T.TRIGGER_ON_SANCTION_REVOKED_SHORT,
    group: 'moderation',
    icon: 'Shield',
    example: T.TRIGGER_ON_SANCTION_REVOKED_EXAMPLE,
  },
  {
    type: 'OnMemberTimedOut',
    sentence: T.TRIGGER_ON_MEMBER_TIMED_OUT_SENTENCE,
    short: T.TRIGGER_ON_MEMBER_TIMED_OUT_SHORT,
    group: 'moderation',
    icon: 'Clock',
    example: T.TRIGGER_ON_MEMBER_TIMED_OUT_EXAMPLE,
  },
  {
    type: 'OnChannelCreated',
    sentence: T.TRIGGER_ON_CHANNEL_CREATED_SENTENCE,
    short: T.TRIGGER_ON_CHANNEL_CREATED_SHORT,
    group: 'server',
    icon: 'MessageSquare',
    example: T.TRIGGER_ON_CHANNEL_CREATED_EXAMPLE,
  },
  {
    type: 'OnChannelHealthAlert',
    sentence: T.TRIGGER_ON_CHANNEL_HEALTH_ALERT_SENTENCE,
    short: T.TRIGGER_ON_CHANNEL_HEALTH_ALERT_SHORT,
    group: 'server',
    icon: 'HeartPulse',
    example: T.TRIGGER_ON_CHANNEL_HEALTH_ALERT_EXAMPLE,
  },
  {
    type: 'OnChannelDeleted',
    sentence: T.TRIGGER_ON_CHANNEL_DELETED_SENTENCE,
    short: T.TRIGGER_ON_CHANNEL_DELETED_SHORT,
    group: 'server',
    icon: 'Trash',
    example: T.TRIGGER_ON_CHANNEL_DELETED_EXAMPLE,
  },
  {
    type: 'OnRoleCreated',
    sentence: T.TRIGGER_ON_ROLE_CREATED_SENTENCE,
    short: T.TRIGGER_ON_ROLE_CREATED_SHORT,
    group: 'server',
    icon: 'UserPlus',
    example: T.TRIGGER_ON_ROLE_CREATED_EXAMPLE,
  },
  {
    type: 'OnRoleDeleted',
    sentence: T.TRIGGER_ON_ROLE_DELETED_SENTENCE,
    short: T.TRIGGER_ON_ROLE_DELETED_SHORT,
    group: 'server',
    icon: 'UserCross',
    example: T.TRIGGER_ON_ROLE_DELETED_EXAMPLE,
  },
  {
    type: 'OnLotteryTicketsBought',
    sentence: T.TRIGGER_ON_LOTTERY_TICKETS_BOUGHT_SENTENCE,
    short: T.TRIGGER_ON_LOTTERY_TICKETS_BOUGHT_SHORT,
    group: 'giveaways',
    icon: 'Coins',
    example: T.TRIGGER_ON_LOTTERY_TICKETS_BOUGHT_EXAMPLE,
  },
  {
    type: 'OnLotteryWinner',
    sentence: T.TRIGGER_ON_LOTTERY_WINNER_SENTENCE,
    short: T.TRIGGER_ON_LOTTERY_WINNER_SHORT,
    group: 'giveaways',
    icon: 'Gift',
    example: T.TRIGGER_ON_LOTTERY_WINNER_EXAMPLE,
  },
  {
    type: 'OnStreamStarted',
    sentence: T.TRIGGER_ON_STREAM_STARTED_SENTENCE,
    short: T.TRIGGER_ON_STREAM_STARTED_SHORT,
    group: 'streams',
    icon: 'Mic',
    example: T.TRIGGER_ON_STREAM_STARTED_EXAMPLE,
  },
  {
    type: 'OnStreamEnded',
    sentence: T.TRIGGER_ON_STREAM_ENDED_SENTENCE,
    short: T.TRIGGER_ON_STREAM_ENDED_SHORT,
    group: 'streams',
    icon: 'Clock',
    example: T.TRIGGER_ON_STREAM_ENDED_EXAMPLE,
  },
  {
    type: 'OnShopPurchase',
    sentence: T.TRIGGER_ON_SHOP_PURCHASE_SENTENCE,
    short: T.TRIGGER_ON_SHOP_PURCHASE_SHORT,
    group: 'shop',
    icon: 'Coins',
    example: T.TRIGGER_ON_SHOP_PURCHASE_EXAMPLE,
  },
  {
    type: 'OnShopOrderRefused',
    sentence: T.TRIGGER_ON_SHOP_ORDER_REFUSED_SENTENCE,
    short: T.TRIGGER_ON_SHOP_ORDER_REFUSED_SHORT,
    group: 'shop',
    icon: 'UserCross',
    example: T.TRIGGER_ON_SHOP_ORDER_REFUSED_EXAMPLE,
  },
  {
    type: 'OnBanAppealSubmitted',
    sentence: T.TRIGGER_ON_BAN_APPEAL_SUBMITTED_SENTENCE,
    short: T.TRIGGER_ON_BAN_APPEAL_SUBMITTED_SHORT,
    group: 'moderation',
    icon: 'FileText',
    example: T.TRIGGER_ON_BAN_APPEAL_SUBMITTED_EXAMPLE,
  },
  {
    type: 'OnBanAppealDecided',
    sentence: T.TRIGGER_ON_BAN_APPEAL_DECIDED_SENTENCE,
    short: T.TRIGGER_ON_BAN_APPEAL_DECIDED_SHORT,
    group: 'moderation',
    icon: 'Shield',
    example: T.TRIGGER_ON_BAN_APPEAL_DECIDED_EXAMPLE,
  },
  {
    type: 'OnCandidatureAccepted',
    sentence: T.TRIGGER_ON_CANDIDATURE_ACCEPTED_SENTENCE,
    short: T.TRIGGER_ON_CANDIDATURE_ACCEPTED_SHORT,
    group: 'staff',
    icon: 'UserPlus',
    example: T.TRIGGER_ON_CANDIDATURE_ACCEPTED_EXAMPLE,
  },
  {
    type: 'OnCandidatureRejected',
    sentence: T.TRIGGER_ON_CANDIDATURE_REJECTED_SENTENCE,
    short: T.TRIGGER_ON_CANDIDATURE_REJECTED_SHORT,
    group: 'staff',
    icon: 'UserCross',
    example: T.TRIGGER_ON_CANDIDATURE_REJECTED_EXAMPLE,
  },
  {
    type: 'OnStaffAbsenceApproved',
    sentence: T.TRIGGER_ON_STAFF_ABSENCE_APPROVED_SENTENCE,
    short: T.TRIGGER_ON_STAFF_ABSENCE_APPROVED_SHORT,
    group: 'staff',
    icon: 'Clock',
    example: T.TRIGGER_ON_STAFF_ABSENCE_APPROVED_EXAMPLE,
  },
  {
    type: 'OnStaffAbsenceEnded',
    sentence: T.TRIGGER_ON_STAFF_ABSENCE_ENDED_SENTENCE,
    short: T.TRIGGER_ON_STAFF_ABSENCE_ENDED_SHORT,
    group: 'staff',
    icon: 'User',
    example: T.TRIGGER_ON_STAFF_ABSENCE_ENDED_EXAMPLE,
  },
  {
    type: 'OnStaffTaskCompleted',
    sentence: T.TRIGGER_ON_STAFF_TASK_COMPLETED_SENTENCE,
    short: T.TRIGGER_ON_STAFF_TASK_COMPLETED_SHORT,
    group: 'staff',
    icon: 'Flag',
    example: T.TRIGGER_ON_STAFF_TASK_COMPLETED_EXAMPLE,
  },
  {
    type: 'OnEventRegistered',
    sentence: T.TRIGGER_ON_EVENT_REGISTERED_SENTENCE,
    short: T.TRIGGER_ON_EVENT_REGISTERED_SHORT,
    group: 'events',
    icon: 'Plus',
    example: T.TRIGGER_ON_EVENT_REGISTERED_EXAMPLE,
  },
  {
    type: 'OnEventPublished',
    sentence: T.TRIGGER_ON_EVENT_PUBLISHED_SENTENCE,
    short: T.TRIGGER_ON_EVENT_PUBLISHED_SHORT,
    group: 'events',
    icon: 'Send',
    example: T.TRIGGER_ON_EVENT_PUBLISHED_EXAMPLE,
  },
];

export function getTrigger(type        )                                  {
  return TRIGGER_LIBRARY.find((trigger) => trigger.type === type);
}

// ============================================================================
// ACTIONS
// ============================================================================

/**
 * Nature d'un champ, qui détermine le contrôle affiché.
 *
 * `richtext` est le seul champ libre : il accepte du texte et des jetons du
 * contexte. `lines` est un texte sur plusieurs lignes, sans jetons, relu par
 * le bot (boutons d'un message). Tous les autres sont des choix fermés, ce qui
 * rend une étape invalide impossible à écrire.
 */

export const ACTION_GROUP_LABELS                              = {
  communication: T.ACTION_GROUP_LABELS_COMMUNICATION,
  roles: T.ACTION_GROUP_LABELS_ROLES,
  rewards: T.ACTION_GROUP_LABELS_REWARDS,
  variables: T.ACTION_GROUP_LABELS_VARIABLES,
  moderation: T.ACTION_GROUP_LABELS_MODERATION,
  support: T.ACTION_GROUP_LABELS_SUPPORT,
  timing: T.ACTION_GROUP_LABELS_TIMING,
};

const MEMBER_FIELD              = { key: 'member', label: T.MEMBER_FIELD_LABEL, kind: 'member' };

const BUTTONS_FIELD              = {
  key: 'buttons',
  label: T.BUTTONS_FIELD_LABEL,
  kind: 'lines',
  option: true,
  optional: true,
  placeholder: T.LIBRARY_BUTTONS_FIELD_PLACEHOLDER,
};

/** Nom d'une variable : rangé dans la configuration du nœud, jamais branché. */
const VARIABLE_NAME_FIELD              = { key: 'name', label: T.VARIABLE_NAME_FIELD_LABEL, kind: 'richtext', option: true, placeholder: T.VARIABLE_NAME_FIELD_PLACEHOLDER };

/** Laissé vide, la variable vaut pour tout le serveur plutôt que pour un membre. */
const VARIABLE_MEMBER_FIELD              = { ...MEMBER_FIELD, optional: true, placeholder: T.VARIABLE_MEMBER_FIELD_PLACEHOLDER };

/**
 * Bornes des actions de récompense, partagées avec l'exécuteur du bot : un
 * montant saisi hors bornes dans l'éditeur avancé est ramené dedans à
 * l'exécution plutôt que refusé.
 */
export const MAX_WORKFLOW_COINS = 1_000_000;
export const MAX_WORKFLOW_XP = 1_000_000;
/** Un an : au-delà, un rôle « temporaire » n'en est plus vraiment un. */
export const MAX_TEMPORARY_ROLE_MINUTES = 525_600;

export const ACTION_LIBRARY                       = [
  {
    type: 'SendMessage',
    label: T.ACTION_SEND_MESSAGE_LABEL,
    sentence: T.ACTION_SEND_MESSAGE_SENTENCE,
    group: 'communication',
    icon: 'MessageSquare',
    fields: [
      { key: 'text', label: T.ACTION_SEND_MESSAGE_FIELD_TEXT_LABEL, kind: 'richtext', placeholder: T.ACTION_SEND_MESSAGE_FIELD_TEXT_PLACEHOLDER },
      { key: 'channel', label: T.ACTION_SEND_MESSAGE_FIELD_CHANNEL_LABEL, kind: 'channel' },
      BUTTONS_FIELD,
    ],
  },
  {
    type: 'SendDM',
    label: T.ACTION_SEND_DM_LABEL,
    sentence: T.ACTION_SEND_DM_SENTENCE,
    group: 'communication',
    icon: 'Send',
    fields: [
      { key: 'text', label: T.ACTION_SEND_DM_FIELD_TEXT_LABEL, kind: 'richtext', placeholder: T.ACTION_SEND_DM_FIELD_TEXT_PLACEHOLDER },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'SendEmbed',
    label: T.ACTION_SEND_EMBED_LABEL,
    sentence: T.ACTION_SEND_EMBED_SENTENCE,
    group: 'communication',
    icon: 'Paper',
    fields: [
      { key: 'title', label: T.ACTION_SEND_EMBED_FIELD_TITLE_LABEL, kind: 'richtext', placeholder: T.ACTION_SEND_EMBED_FIELD_TITLE_PLACEHOLDER },
      { key: 'description', label: T.ACTION_SEND_EMBED_FIELD_DESCRIPTION_LABEL, kind: 'richtext', placeholder: T.ACTION_SEND_EMBED_FIELD_DESCRIPTION_PLACEHOLDER },
      { key: 'channel', label: T.ACTION_SEND_EMBED_FIELD_CHANNEL_LABEL, kind: 'channel' },
      { key: 'color', label: T.ACTION_SEND_EMBED_FIELD_COLOR_LABEL, kind: 'color', option: true, defaultValue: '#5865F2' },
      BUTTONS_FIELD,
    ],
  },
  {
    type: 'AddRole',
    label: T.ACTION_ADD_ROLE_LABEL,
    sentence: T.ACTION_ADD_ROLE_SENTENCE,
    group: 'roles',
    icon: 'Shield',
    fields: [
      { key: 'role', label: T.ACTION_ADD_ROLE_FIELD_ROLE_LABEL, kind: 'role' },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'RemoveRole',
    label: T.ACTION_REMOVE_ROLE_LABEL,
    sentence: T.ACTION_REMOVE_ROLE_SENTENCE,
    group: 'roles',
    icon: 'Shield',
    fields: [
      { key: 'role', label: T.ACTION_REMOVE_ROLE_FIELD_ROLE_LABEL, kind: 'role' },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'SetNickname',
    label: T.ACTION_SET_NICKNAME_LABEL,
    sentence: T.ACTION_SET_NICKNAME_SENTENCE,
    group: 'roles',
    icon: 'Pen',
    fields: [
      MEMBER_FIELD,
      { key: 'nickname', label: T.ACTION_SET_NICKNAME_FIELD_NICKNAME_LABEL, kind: 'richtext', placeholder: T.ACTION_SET_NICKNAME_FIELD_NICKNAME_PLACEHOLDER },
    ],
  },
  {
    type: 'TimeoutMember',
    label: T.ACTION_TIMEOUT_MEMBER_LABEL,
    sentence: T.ACTION_TIMEOUT_MEMBER_SENTENCE,
    group: 'moderation',
    icon: 'AlertTriangle',
    fields: [
      MEMBER_FIELD,
      { key: 'minutes', label: T.ACTION_TIMEOUT_MEMBER_FIELD_MINUTES_LABEL, kind: 'number', defaultValue: 10, min: 1, max: 40_320 },
      { key: 'reason', label: T.ACTION_TIMEOUT_MEMBER_FIELD_REASON_LABEL, kind: 'richtext', optional: true, placeholder: T.ACTION_TIMEOUT_MEMBER_FIELD_REASON_PLACEHOLDER },
    ],
  },
  {
    type: 'KickMember',
    label: T.ACTION_KICK_MEMBER_LABEL,
    sentence: T.ACTION_KICK_MEMBER_SENTENCE,
    group: 'moderation',
    icon: 'UserCross',
    fields: [
      MEMBER_FIELD,
      { key: 'reason', label: T.ACTION_KICK_MEMBER_FIELD_REASON_LABEL, kind: 'richtext', optional: true, placeholder: T.ACTION_KICK_MEMBER_FIELD_REASON_PLACEHOLDER },
    ],
  },
  {
    type: 'DeleteMessage',
    label: T.ACTION_DELETE_MESSAGE_LABEL,
    sentence: T.ACTION_DELETE_MESSAGE_SENTENCE,
    group: 'moderation',
    icon: 'Trash',
    fields: [
      { key: 'message', label: T.ACTION_DELETE_MESSAGE_FIELD_MESSAGE_LABEL, kind: 'message' },
    ],
  },
  {
    type: 'AddReaction',
    label: T.ACTION_ADD_REACTION_LABEL,
    sentence: T.ACTION_ADD_REACTION_SENTENCE,
    group: 'communication',
    icon: 'Sparkles',
    fields: [
      { key: 'message', label: T.ACTION_ADD_REACTION_FIELD_MESSAGE_LABEL, kind: 'message' },
      { key: 'emoji', label: T.ACTION_ADD_REACTION_FIELD_EMOJI_LABEL, kind: 'richtext', placeholder: '👍' },
    ],
  },
  {
    type: 'PinMessage',
    label: T.ACTION_PIN_MESSAGE_LABEL,
    sentence: T.ACTION_PIN_MESSAGE_SENTENCE,
    group: 'communication',
    icon: 'Pin',
    fields: [
      { key: 'message', label: T.ACTION_PIN_MESSAGE_FIELD_MESSAGE_LABEL, kind: 'message' },
    ],
  },
  {
    type: 'LockChannel',
    label: T.ACTION_LOCK_CHANNEL_LABEL,
    sentence: T.ACTION_LOCK_CHANNEL_SENTENCE,
    group: 'moderation',
    icon: 'Lock',
    fields: [{ key: 'channel', label: T.ACTION_LOCK_CHANNEL_FIELD_CHANNEL_LABEL, kind: 'channel' }],
  },
  {
    type: 'UnlockChannel',
    label: T.ACTION_UNLOCK_CHANNEL_LABEL,
    sentence: T.ACTION_UNLOCK_CHANNEL_SENTENCE,
    group: 'moderation',
    icon: 'Lock',
    fields: [{ key: 'channel', label: T.ACTION_UNLOCK_CHANNEL_FIELD_CHANNEL_LABEL, kind: 'channel' }],
  },
  {
    type: 'SetSlowmode',
    label: T.ACTION_SET_SLOWMODE_LABEL,
    sentence: T.ACTION_SET_SLOWMODE_SENTENCE,
    group: 'moderation',
    icon: 'Clock',
    fields: [
      { key: 'channel', label: T.ACTION_SET_SLOWMODE_FIELD_CHANNEL_LABEL, kind: 'channel' },
      { key: 'seconds', label: T.ACTION_SET_SLOWMODE_FIELD_SECONDS_LABEL, kind: 'number', defaultValue: 30, min: 0, max: 21_600 },
    ],
  },
  {
    type: 'CreateThread',
    label: T.ACTION_CREATE_THREAD_LABEL,
    sentence: T.ACTION_CREATE_THREAD_SENTENCE,
    group: 'communication',
    icon: 'MessageSquare',
    fields: [
      { key: 'name', label: T.ACTION_CREATE_THREAD_FIELD_NAME_LABEL, kind: 'richtext', placeholder: T.ACTION_CREATE_THREAD_FIELD_NAME_PLACEHOLDER },
      { key: 'channel', label: T.ACTION_CREATE_THREAD_FIELD_CHANNEL_LABEL, kind: 'channel' },
      { key: 'message', label: T.ACTION_CREATE_THREAD_FIELD_MESSAGE_LABEL, kind: 'message', optional: true },
    ],
  },
  {
    type: 'BanMember',
    label: T.ACTION_BAN_MEMBER_LABEL,
    sentence: T.ACTION_BAN_MEMBER_SENTENCE,
    group: 'moderation',
    icon: 'Shield',
    fields: [
      MEMBER_FIELD,
      { key: 'days', label: T.ACTION_BAN_MEMBER_FIELD_DAYS_LABEL, kind: 'number', optional: true, defaultValue: 0, min: 0, max: 3650 },
      { key: 'reason', label: T.ACTION_BAN_MEMBER_FIELD_REASON_LABEL, kind: 'richtext', optional: true, placeholder: T.ACTION_BAN_MEMBER_FIELD_REASON_PLACEHOLDER },
    ],
  },
  {
    type: 'CreateTicket',
    label: T.ACTION_CREATE_TICKET_LABEL,
    sentence: T.ACTION_CREATE_TICKET_SENTENCE,
    group: 'support',
    icon: 'TextBubble',
    fields: [
      { key: 'subject', label: T.ACTION_CREATE_TICKET_FIELD_SUBJECT_LABEL, kind: 'richtext', placeholder: T.ACTION_CREATE_TICKET_FIELD_SUBJECT_PLACEHOLDER },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'ReplyToMessage',
    label: T.ACTION_REPLY_TO_MESSAGE_LABEL,
    sentence: T.ACTION_REPLY_TO_MESSAGE_SENTENCE,
    group: 'communication',
    icon: 'MessageSquare',
    fields: [
      { key: 'message', label: T.ACTION_REPLY_TO_MESSAGE_FIELD_MESSAGE_LABEL, kind: 'message' },
      { key: 'text', label: T.ACTION_REPLY_TO_MESSAGE_FIELD_TEXT_LABEL, kind: 'richtext', placeholder: T.ACTION_REPLY_TO_MESSAGE_FIELD_TEXT_PLACEHOLDER },
    ],
  },
  {
    type: 'AddTemporaryRole',
    label: T.ACTION_ADD_TEMPORARY_ROLE_LABEL,
    sentence: T.ACTION_ADD_TEMPORARY_ROLE_SENTENCE,
    group: 'roles',
    icon: 'Clock',
    fields: [
      { key: 'role', label: T.ACTION_ADD_TEMPORARY_ROLE_FIELD_ROLE_LABEL, kind: 'role' },
      MEMBER_FIELD,
      { key: 'minutes', label: T.ACTION_ADD_TEMPORARY_ROLE_FIELD_MINUTES_LABEL, kind: 'number', defaultValue: 60, min: 1, max: MAX_TEMPORARY_ROLE_MINUTES },
    ],
  },
  {
    type: 'GiveCoins',
    label: T.ACTION_GIVE_COINS_LABEL,
    sentence: T.ACTION_GIVE_COINS_SENTENCE,
    group: 'rewards',
    icon: 'Coins',
    fields: [
      { key: 'amount', label: T.ACTION_GIVE_COINS_FIELD_AMOUNT_LABEL, kind: 'number', defaultValue: 50, min: 1, max: MAX_WORKFLOW_COINS },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'RemoveCoins',
    label: T.ACTION_REMOVE_COINS_LABEL,
    sentence: T.ACTION_REMOVE_COINS_SENTENCE,
    group: 'rewards',
    icon: 'Coins',
    fields: [
      { key: 'amount', label: T.ACTION_REMOVE_COINS_FIELD_AMOUNT_LABEL, kind: 'number', defaultValue: 50, min: 1, max: MAX_WORKFLOW_COINS },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'GiveXp',
    label: T.ACTION_GIVE_XP_LABEL,
    sentence: T.ACTION_GIVE_XP_SENTENCE,
    group: 'rewards',
    icon: 'Sparkles',
    fields: [
      { key: 'amount', label: T.ACTION_GIVE_XP_FIELD_AMOUNT_LABEL, kind: 'number', defaultValue: 100, min: 1, max: MAX_WORKFLOW_XP },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'AddMemberNote',
    label: T.ACTION_ADD_MEMBER_NOTE_LABEL,
    sentence: T.ACTION_ADD_MEMBER_NOTE_SENTENCE,
    group: 'moderation',
    icon: 'TextBubble',
    fields: [
      { key: 'text', label: T.ACTION_ADD_MEMBER_NOTE_FIELD_TEXT_LABEL, kind: 'richtext', placeholder: T.ACTION_ADD_MEMBER_NOTE_FIELD_TEXT_PLACEHOLDER },
      MEMBER_FIELD,
    ],
  },
  {
    type: 'KeepMessage',
    label: T.ACTION_KEEP_MESSAGE_LABEL,
    sentence: T.ACTION_KEEP_MESSAGE_SENTENCE,
    group: 'communication',
    icon: 'Edit',
    fields: [
      { key: 'text', label: T.ACTION_KEEP_MESSAGE_FIELD_TEXT_LABEL, kind: 'richtext', placeholder: T.ACTION_KEEP_MESSAGE_FIELD_TEXT_PLACEHOLDER },
      { key: 'channel', label: T.ACTION_KEEP_MESSAGE_FIELD_CHANNEL_LABEL, kind: 'channel' },
    ],
  },
  {
    type: 'SendLogMessage',
    label: T.ACTION_SEND_LOG_MESSAGE_LABEL,
    sentence: T.ACTION_SEND_LOG_MESSAGE_SENTENCE,
    group: 'moderation',
    icon: 'FileText',
    fields: [
      { key: 'text', label: T.ACTION_SEND_LOG_MESSAGE_FIELD_TEXT_LABEL, kind: 'richtext', placeholder: T.ACTION_SEND_LOG_MESSAGE_FIELD_TEXT_PLACEHOLDER },
    ],
  },
  {
    type: 'AddToVariable',
    label: T.ACTION_ADD_TO_VARIABLE_LABEL,
    sentence: T.ACTION_ADD_TO_VARIABLE_SENTENCE,
    group: 'variables',
    icon: 'Plus',
    fields: [
      { key: 'amount', label: T.ACTION_ADD_TO_VARIABLE_FIELD_AMOUNT_LABEL, kind: 'number', defaultValue: 1 },
      VARIABLE_NAME_FIELD,
      VARIABLE_MEMBER_FIELD,
    ],
  },
  {
    type: 'SetVariable',
    label: T.ACTION_SET_VARIABLE_LABEL,
    sentence: T.ACTION_SET_VARIABLE_SENTENCE,
    group: 'variables',
    icon: 'Edit',
    fields: [
      VARIABLE_NAME_FIELD,
      VARIABLE_MEMBER_FIELD,
      { key: 'amount', label: T.ACTION_SET_VARIABLE_FIELD_AMOUNT_LABEL, kind: 'number', defaultValue: 0 },
    ],
  },
];

export function getAction(type        )                                 {
  return ACTION_LIBRARY.find((action) => action.type === type);
}

/**
 * Actions proposables pour un déclencheur donné.
 *
 * Une action réclamant un membre n'a aucun sens si le déclencheur n'en fournit
 * pas : plutôt que de la laisser choisir puis échouer à la validation, on ne la
 * propose pas. C'est le principal garde-fou de l'éditeur simple.
 */
/**
 * Entités qu'aucun choix fixe ne peut fournir : elles viennent forcément du
 * déclencheur. Un rôle ou un salon, eux, se prennent dans une liste du serveur,
 * donc une action qui n'en demande que cela reste toujours réalisable.
 */
const CONTEXT_ONLY_FIELDS                                           = {
  member: 'Member',
  message: 'Message',
};

export function availableActions(triggerType        )                       {
  const roots = new Set(
    contextTokens(triggerType).filter((token) => token.root).map((token) => token.type),
  );

  return ACTION_LIBRARY.filter((action) => action.fields.every((field) => {
    const needed = CONTEXT_ONLY_FIELDS[field.kind];
    return field.optional || !needed || roots.has(needed);
  }));
}

// ============================================================================
// CONDITIONS
// ============================================================================

/** Comparaisons numériques, formulées sans symbole mathématique. */
export const NUMBER_OPERATORS                      = [
  { value: 'lt', label: T.NUMBER_OPERATORS_LT_LABEL },
  { value: 'lte', label: T.NUMBER_OPERATORS_LTE_LABEL },
  { value: 'gt', label: T.NUMBER_OPERATORS_GT_LABEL },
  { value: 'gte', label: T.NUMBER_OPERATORS_GTE_LABEL },
  { value: 'eq', label: T.NUMBER_OPERATORS_EQ_LABEL },
  { value: 'neq', label: T.NUMBER_OPERATORS_NEQ_LABEL },
];

/**
 * Traduction d'une condition en nœud booléen.
 *
 * `inputs` mélange volontairement chemins de contexte et valeur saisie : les
 * deux sont des `ValueRef`, donc la compilation les traite de la même façon et
 * une condition n'a aucun code de câblage qui lui soit propre.
 */

/** Valeur saisie par l'utilisateur, avec repli sur un texte vide. */
function userValue(test               )           {
  return test.value ?? { from: 'text', template: '' };
}

const ctx = (path        )           => ({ from: 'context', path });

/**
 * Texte saisi ramené à la forme d'une clé de bouton, comme à l'envoi :
 * « S'inscrire » retrouve « s-inscrire ». Un texte à jetons est laissé tel
 * quel, sa valeur n'étant connue qu'à l'exécution.
 */
function asButtonKey(value          )           {
  if (value.from !== 'text' || value.template.includes('{')) return value;
  return { from: 'text', template: normalizeButtonKey(value.template) };
}

/** Condition portée par un booléen du contexte. */
function flag(key        , path        , sentence        , negativeSentence        , group                 = 'member')                        {
  return { key, group, sentence, negativeSentence, requires: [path], build: () => ({ direct: ctx(path) }) };
}

/** Condition comparant un nombre du contexte à la valeur saisie. */
function numeric(key        , path        , sentence        , negativeSentence        , group                 = 'member')                        {
  return {
    key, group, sentence, negativeSentence, requires: [path],
    valueKind: 'number', operators: NUMBER_OPERATORS, defaultOperator: 'gte',
    build: (test) => ({ node: 'Compare', inputs: { a: ctx(path), b: userValue(test) }, config: { operator: test.operator ?? 'gte' } }),
  };
}

/** Condition sur un texte du contexte : égalité ou inclusion, sans tenir compte de la casse. */
function textual(key        , group                , path        , node                               , sentence        , negativeSentence        )                        {
  return {
    key, group, sentence, negativeSentence, requires: [path], valueKind: 'richtext',
    build: (test) => {
      const [left, right] = node === 'TextEquals' ? ['a', 'b'] : ['text', 'search'];
      return { node, inputs: { [left]: ctx(path), [right]: userValue(test) } };
    },
  };
}

export const CONDITION_LIBRARY                          = [
  {
    key: 'member.hasRole',
    sentence: T.CONDITION_MEMBER_HAS_ROLE_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_HAS_ROLE_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member'],
    valueKind: 'role',
    build: (test) => ({ node: 'HasRole', inputs: { member: ctx('member'), role: userValue(test) } }),
  },
  flag('member.hasServerTag', 'member.hasServerTag',
    T.CONDITION_MEMBER_HAS_SERVER_TAG_SENTENCE, T.CONDITION_MEMBER_HAS_SERVER_TAG_NEGATIVE_SENTENCE),
  textual('member.serverTag', 'member', 'member.serverTag', 'TextEquals',
    T.CONDITION_MEMBER_SERVER_TAG_SENTENCE, T.CONDITION_MEMBER_SERVER_TAG_NEGATIVE_SENTENCE),
  flag('member.isBooster', 'member.isBooster',
    T.CONDITION_MEMBER_IS_BOOSTER_SENTENCE, T.CONDITION_MEMBER_IS_BOOSTER_NEGATIVE_SENTENCE),
  flag('member.isAdmin', 'member.isAdmin',
    T.CONDITION_MEMBER_IS_ADMIN_SENTENCE, T.CONDITION_MEMBER_IS_ADMIN_NEGATIVE_SENTENCE),
  numeric('member.roleCount', 'member.roleCount',
    T.CONDITION_MEMBER_ROLE_COUNT_SENTENCE, T.CONDITION_MEMBER_ROLE_COUNT_NEGATIVE_SENTENCE),
  numeric('member.level', 'member.level',
    T.CONDITION_MEMBER_LEVEL_SENTENCE, T.CONDITION_MEMBER_LEVEL_NEGATIVE_SENTENCE),
  textual('member.nameContains', 'member', 'member.displayName', 'TextContains',
    T.CONDITION_MEMBER_NAME_CONTAINS_SENTENCE, T.CONDITION_MEMBER_NAME_CONTAINS_NEGATIVE_SENTENCE),
  textual('member.usernameContains', 'member', 'member.tag', 'TextContains',
    T.CONDITION_MEMBER_USERNAME_CONTAINS_SENTENCE, T.CONDITION_MEMBER_USERNAME_CONTAINS_NEGATIVE_SENTENCE),
  {
    key: 'member.hasAnyRole',
    sentence: T.CONDITION_MEMBER_HAS_ANY_ROLE_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_HAS_ANY_ROLE_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member'],
    // Valeur : identifiants de rôles séparés par des virgules, dans un texte.
    valueKind: 'roles',
    build: (test) => ({ node: 'HasAnyRole', inputs: { member: ctx('member'), roles: userValue(test) } }),
  },
  {
    key: 'member.accountAge',
    sentence: T.CONDITION_MEMBER_ACCOUNT_AGE_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_ACCOUNT_AGE_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member.accountAgeDays'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'lt',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('member.accountAgeDays'), b: userValue(test) },
      config: { operator: test.operator ?? 'lt' },
    }),
  },
  {
    key: 'member.riskScore',
    sentence: T.CONDITION_MEMBER_RISK_SCORE_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_RISK_SCORE_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member.riskScore'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gt',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('member.riskScore'), b: userValue(test) },
      config: { operator: test.operator ?? 'gt' },
    }),
  },
  {
    key: 'member.hasAvatar',
    sentence: T.CONDITION_MEMBER_HAS_AVATAR_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_HAS_AVATAR_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member.hasAvatar'],
    build: () => ({ direct: ctx('member.hasAvatar') }),
  },
  {
    key: 'member.tenure',
    sentence: T.CONDITION_MEMBER_TENURE_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_TENURE_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member.joinedDaysAgo'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('member.joinedDaysAgo'), b: userValue(test) },
      config: { operator: test.operator ?? 'gte' },
    }),
  },
  {
    key: 'member.runsToday',
    sentence: T.CONDITION_MEMBER_RUNS_TODAY_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_RUNS_TODAY_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['run.memberToday'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'lte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('run.memberToday'), b: userValue(test) },
      config: { operator: test.operator ?? 'lte' },
    }),
  },
  {
    key: 'member.runsThisHour',
    sentence: T.CONDITION_MEMBER_RUNS_THIS_HOUR_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_RUNS_THIS_HOUR_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['run.memberThisHour'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'lte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('run.memberThisHour'), b: userValue(test) },
      config: { operator: test.operator ?? 'lte' },
    }),
  },
  {
    key: 'member.isBot',
    sentence: T.CONDITION_MEMBER_IS_BOT_SENTENCE,
    negativeSentence: T.CONDITION_MEMBER_IS_BOT_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member.isBot'],
    build: () => ({ direct: ctx('member.isBot') }),
  },
  {
    key: 'message.contains',
    sentence: T.CONDITION_MESSAGE_CONTAINS_SENTENCE,
    negativeSentence: T.CONDITION_MESSAGE_CONTAINS_NEGATIVE_SENTENCE,
    group: 'message',
    requires: ['message.content'],
    valueKind: 'richtext',
    build: (test) => ({
      node: 'TextContains',
      inputs: { text: ctx('message.content'), search: userValue(test) },
    }),
  },
  {
    // Un mot-clé envoyé seul (« !regles ») : « contient » répondrait aussi
    // quand il apparaît au milieu d'une phrase.
    key: 'message.is',
    sentence: T.CONDITION_MESSAGE_IS_SENTENCE,
    negativeSentence: T.CONDITION_MESSAGE_IS_NEGATIVE_SENTENCE,
    group: 'message',
    requires: ['message.content'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('message.content'), b: userValue(test) } }),
  },
  {
    key: 'message.length',
    sentence: T.CONDITION_MESSAGE_LENGTH_SENTENCE,
    negativeSentence: T.CONDITION_MESSAGE_LENGTH_NEGATIVE_SENTENCE,
    group: 'message',
    requires: ['message.length'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gt',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('message.length'), b: userValue(test) },
      config: { operator: test.operator ?? 'gt' },
    }),
  },
  {
    key: 'message.startsWith',
    sentence: T.CONDITION_MESSAGE_STARTS_WITH_SENTENCE,
    negativeSentence: T.CONDITION_MESSAGE_STARTS_WITH_NEGATIVE_SENTENCE,
    group: 'message',
    requires: ['message.content'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextStartsWith', inputs: { text: ctx('message.content'), search: userValue(test) } }),
  },
  flag('message.hasLink', 'message.hasLink',
    T.CONDITION_MESSAGE_HAS_LINK_SENTENCE, T.CONDITION_MESSAGE_HAS_LINK_NEGATIVE_SENTENCE, 'message'),
  flag('message.hasAttachment', 'message.hasAttachment',
    T.CONDITION_MESSAGE_HAS_ATTACHMENT_SENTENCE, T.CONDITION_MESSAGE_HAS_ATTACHMENT_NEGATIVE_SENTENCE, 'message'),
  flag('message.hasMention', 'message.hasMention',
    T.CONDITION_MESSAGE_HAS_MENTION_SENTENCE, T.CONDITION_MESSAGE_HAS_MENTION_NEGATIVE_SENTENCE, 'message'),
  {
    key: 'channel.is',
    sentence: T.CONDITION_CHANNEL_IS_SENTENCE,
    negativeSentence: T.CONDITION_CHANNEL_IS_NEGATIVE_SENTENCE,
    group: 'channel',
    requires: ['channel'],
    valueKind: 'channel',
    build: (test) => ({ node: 'ChannelEquals', inputs: { a: ctx('channel'), b: userValue(test) } }),
  },
  textual('channel.nameContains', 'channel', 'channel.name', 'TextContains',
    T.CONDITION_CHANNEL_NAME_CONTAINS_SENTENCE, T.CONDITION_CHANNEL_NAME_CONTAINS_NEGATIVE_SENTENCE),
  textual('channel.category', 'channel', 'channel.categoryName', 'TextEquals',
    T.CONDITION_CHANNEL_CATEGORY_SENTENCE, T.CONDITION_CHANNEL_CATEGORY_NEGATIVE_SENTENCE),
  {
    key: 'emoji.is',
    sentence: T.CONDITION_EMOJI_IS_SENTENCE,
    negativeSentence: T.CONDITION_EMOJI_IS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['emoji'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('emoji'), b: userValue(test) } }),
  },
  {
    key: 'button.is',
    sentence: T.CONDITION_BUTTON_IS_SENTENCE,
    negativeSentence: T.CONDITION_BUTTON_IS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['button'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('button'), b: asButtonKey(userValue(test)) } }),
  },
  {
    key: 'sanction.is',
    sentence: T.CONDITION_SANCTION_IS_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['type'],
    valueKind: 'richtext',
    legacy: true,
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('type'), b: userValue(test) } }),
  },
  {
    key: 'sanction.isWarn',
    sentence: T.CONDITION_SANCTION_IS_WARN_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_WARN_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isWarn'],
    build: () => ({ direct: ctx('isWarn') }),
  },
  {
    key: 'sanction.isTimeout',
    sentence: T.CONDITION_SANCTION_IS_TIMEOUT_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_TIMEOUT_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isTimeout'],
    build: () => ({ direct: ctx('isTimeout') }),
  },
  {
    key: 'sanction.isKick',
    sentence: T.CONDITION_SANCTION_IS_KICK_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_KICK_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isKick'],
    build: () => ({ direct: ctx('isKick') }),
  },
  {
    key: 'sanction.isBan',
    sentence: T.CONDITION_SANCTION_IS_BAN_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_BAN_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isBan'],
    build: () => ({ direct: ctx('isBan') }),
  },
  {
    key: 'sanction.isSoftban',
    sentence: T.CONDITION_SANCTION_IS_SOFTBAN_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_SOFTBAN_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isSoftban'],
    build: () => ({ direct: ctx('isSoftban') }),
  },
  {
    key: 'aegis.isToxic',
    sentence: T.CONDITION_AEGIS_IS_TOXIC_SENTENCE,
    negativeSentence: T.CONDITION_AEGIS_IS_TOXIC_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isToxic'],
    build: () => ({ direct: ctx('isToxic') }),
  },
  {
    key: 'aegis.isHarassment',
    sentence: T.CONDITION_AEGIS_IS_HARASSMENT_SENTENCE,
    negativeSentence: T.CONDITION_AEGIS_IS_HARASSMENT_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isHarassment'],
    build: () => ({ direct: ctx('isHarassment') }),
  },
  {
    key: 'aegis.isConflict',
    sentence: T.CONDITION_AEGIS_IS_CONFLICT_SENTENCE,
    negativeSentence: T.CONDITION_AEGIS_IS_CONFLICT_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isConflict'],
    build: () => ({ direct: ctx('isConflict') }),
  },
  {
    key: 'aegis.isDistress',
    sentence: T.CONDITION_AEGIS_IS_DISTRESS_SENTENCE,
    negativeSentence: T.CONDITION_AEGIS_IS_DISTRESS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isDistress'],
    build: () => ({ direct: ctx('isDistress') }),
  },
  {
    key: 'aegis.isAutomatic',
    sentence: T.CONDITION_AEGIS_IS_AUTOMATIC_SENTENCE,
    negativeSentence: T.CONDITION_AEGIS_IS_AUTOMATIC_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isAutomatic'],
    build: () => ({ direct: ctx('isAutomatic') }),
  },
  {
    key: 'aegis.score',
    sentence: T.CONDITION_AEGIS_SCORE_SENTENCE,
    negativeSentence: T.CONDITION_AEGIS_SCORE_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['score', 'isToxic'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('score'), b: userValue(test) },
      config: { operator: test.operator ?? 'gte' },
    }),
  },
  {
    key: 'verification.isCaptcha',
    sentence: T.CONDITION_VERIFICATION_IS_CAPTCHA_SENTENCE,
    negativeSentence: T.CONDITION_VERIFICATION_IS_CAPTCHA_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isCaptcha'],
    build: () => ({ direct: ctx('isCaptcha') }),
  },
  {
    key: 'sanction.isUnban',
    sentence: T.CONDITION_SANCTION_IS_UNBAN_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_UNBAN_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isUnban'],
    build: () => ({ direct: ctx('isUnban') }),
  },
  {
    key: 'sanction.isUntimeout',
    sentence: T.CONDITION_SANCTION_IS_UNTIMEOUT_SENTENCE,
    negativeSentence: T.CONDITION_SANCTION_IS_UNTIMEOUT_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isUntimeout'],
    build: () => ({ direct: ctx('isUntimeout') }),
  },
  textual('quest.is', 'context', 'quest', 'TextEquals',
    T.CONDITION_QUEST_IS_SENTENCE, T.CONDITION_QUEST_IS_NEGATIVE_SENTENCE),
  {
    key: 'form.is',
    sentence: T.CONDITION_FORM_IS_SENTENCE,
    negativeSentence: T.CONDITION_FORM_IS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['formName'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('formName'), b: userValue(test) } }),
  },
  {
    key: 'form.answersContain',
    sentence: T.CONDITION_FORM_ANSWERS_CONTAIN_SENTENCE,
    negativeSentence: T.CONDITION_FORM_ANSWERS_CONTAIN_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['answers'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextContains', inputs: { text: ctx('answers'), search: userValue(test) } }),
  },
  {
    key: 'suggestion.isApproved',
    sentence: T.CONDITION_SUGGESTION_IS_APPROVED_SENTENCE,
    negativeSentence: T.CONDITION_SUGGESTION_IS_APPROVED_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isApproved'],
    build: () => ({ direct: ctx('isApproved') }),
  },
  {
    key: 'suggestion.isInProgress',
    sentence: T.CONDITION_SUGGESTION_IS_IN_PROGRESS_SENTENCE,
    negativeSentence: T.CONDITION_SUGGESTION_IS_IN_PROGRESS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isInProgress'],
    build: () => ({ direct: ctx('isInProgress') }),
  },
  {
    key: 'suggestion.isRejected',
    sentence: T.CONDITION_SUGGESTION_IS_REJECTED_SENTENCE,
    negativeSentence: T.CONDITION_SUGGESTION_IS_REJECTED_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isRejected'],
    build: () => ({ direct: ctx('isRejected') }),
  },
  {
    key: 'suggestion.isImplemented',
    sentence: T.CONDITION_SUGGESTION_IS_IMPLEMENTED_SENTENCE,
    negativeSentence: T.CONDITION_SUGGESTION_IS_IMPLEMENTED_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isImplemented'],
    build: () => ({ direct: ctx('isImplemented') }),
  },
  {
    key: 'ticket.rating',
    sentence: T.CONDITION_TICKET_RATING_SENTENCE,
    negativeSentence: T.CONDITION_TICKET_RATING_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['rating'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'lte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('rating'), b: userValue(test) },
      config: { operator: test.operator ?? 'lte' },
    }),
  },
  {
    key: 'reputation.points',
    sentence: T.CONDITION_REPUTATION_POINTS_SENTENCE,
    negativeSentence: T.CONDITION_REPUTATION_POINTS_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['reputation'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('reputation'), b: userValue(test) },
      config: { operator: test.operator ?? 'gte' },
    }),
  },
  {
    key: 'ticket.type',
    sentence: T.CONDITION_TICKET_TYPE_SENTENCE,
    negativeSentence: T.CONDITION_TICKET_TYPE_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['ticketType'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('ticketType'), b: userValue(test) } }),
  },
  {
    key: 'invite.code',
    sentence: T.CONDITION_INVITE_CODE_SENTENCE,
    negativeSentence: T.CONDITION_INVITE_CODE_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['inviteCode'],
    valueKind: 'richtext',
    build: (test) => ({ node: 'TextEquals', inputs: { a: ctx('inviteCode'), b: userValue(test) } }),
  },
  {
    key: 'fun.isGuessNumber',
    sentence: T.CONDITION_FUN_IS_GUESS_NUMBER_SENTENCE,
    negativeSentence: T.CONDITION_FUN_IS_GUESS_NUMBER_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isGuessNumber'],
    build: () => ({ direct: ctx('isGuessNumber') }),
  },
  {
    key: 'fun.isEmojiRiddle',
    sentence: T.CONDITION_FUN_IS_EMOJI_RIDDLE_SENTENCE,
    negativeSentence: T.CONDITION_FUN_IS_EMOJI_RIDDLE_NEGATIVE_SENTENCE,
    group: 'context',
    requires: ['isEmojiRiddle'],
    build: () => ({ direct: ctx('isEmojiRiddle') }),
  },
  {
    key: 'guild.memberCount',
    sentence: T.CONDITION_GUILD_MEMBER_COUNT_SENTENCE,
    negativeSentence: T.CONDITION_GUILD_MEMBER_COUNT_NEGATIVE_SENTENCE,
    group: 'guild',
    requires: ['guild.memberCount'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: ctx('guild.memberCount'), b: userValue(test) },
      config: { operator: test.operator ?? 'gte' },
    }),
  },
  numeric('guild.hour', 'guild.hour',
    T.CONDITION_GUILD_HOUR_SENTENCE, T.CONDITION_GUILD_HOUR_NEGATIVE_SENTENCE, 'guild'),
  textual('guild.weekday', 'guild', 'guild.weekday', 'TextEquals',
    T.CONDITION_GUILD_WEEKDAY_SENTENCE, T.CONDITION_GUILD_WEEKDAY_NEGATIVE_SENTENCE),
  flag('guild.isWeekend', 'guild.isWeekend',
    T.CONDITION_GUILD_IS_WEEKEND_SENTENCE, T.CONDITION_GUILD_IS_WEEKEND_NEGATIVE_SENTENCE, 'guild'),
  {
    key: 'variable.member',
    sentence: T.CONDITION_VARIABLE_MEMBER_SENTENCE,
    negativeSentence: T.CONDITION_VARIABLE_MEMBER_NEGATIVE_SENTENCE,
    group: 'member',
    requires: ['member'],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: { from: 'variable', name: test.name ?? '', scope: 'member' }, b: userValue(test) },
      config: { operator: test.operator ?? 'gte' },
    }),
  },
  {
    key: 'variable.server',
    sentence: T.CONDITION_VARIABLE_SERVER_SENTENCE,
    negativeSentence: T.CONDITION_VARIABLE_SERVER_NEGATIVE_SENTENCE,
    group: 'guild',
    requires: [],
    valueKind: 'number',
    operators: NUMBER_OPERATORS,
    defaultOperator: 'gte',
    build: (test) => ({
      node: 'Compare',
      inputs: { a: { from: 'variable', name: test.name ?? '', scope: 'server' }, b: userValue(test) },
      config: { operator: test.operator ?? 'gte' },
    }),
  },
];

export function getCondition(key        )                                    {
  return CONDITION_LIBRARY.find((condition) => condition.key === key);
}

/** Conditions formulables avec le contexte d'un déclencheur donné. */
export function availableConditions(triggerType        )                          {
  const paths = new Set(contextTokens(triggerType).map((token) => token.path));
  return CONDITION_LIBRARY.filter(
    (condition) => !condition.legacy && condition.requires.every((path) => paths.has(path)),
  );
}
