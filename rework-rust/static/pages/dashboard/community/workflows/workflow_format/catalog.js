// Generated from `packages/shared/src/workflow/catalog.ts` by `scripts/workflow_from_shared.mjs`: do not edit.
import * as T from 'kotbo/workflow-texts';


/**
 * Catalogue des nœuds disponibles.
 *
 * Source de vérité unique : l'éditeur en déduit la palette et la forme des
 * blocs, le moteur en déduit les ports à évaluer. Ajouter un nœud ici sans
 * écrire son exécuteur côté bot le fera échouer à la validation.
 */

/**
 * Nom affiché des mini-jeux gagnables, exposé par le port « Jeu » du
 * déclencheur. Les clés sont celles de l'événement `fun:game-won`.
 */
export const FUN_GAME_LABELS                         = {
  guess_number: 'Nombre mystère',
  emoji_riddle: 'Rébus emoji',
};

/** Libellé des raretés de poisson, exposé par le port « Rareté » de « Poisson pêché ». */
export const FISH_RARITY_LABELS                         = {
  COMMON: 'Commun',
  UNCOMMON: 'Peu commun',
  RARE: 'Rare',
  EPIC: 'Épique',
  LEGENDARY: 'Légendaire',
};

/** Libellé des priorités d'une tâche du staff, exposé par « Tâche du staff terminée ». */
export const TASK_PRIORITY_LABELS                         = {
  LOW: 'Basse',
  MEDIUM: 'Moyenne',
  HIGH: 'Haute',
};

/** Libellé des récompenses de drop, exposé par le port « Récompense » de « Drop ramassé ». */
export const DROP_REWARD_LABELS                         = {
  XP: 'XP',
  RPG_XP: 'XP de jeu',
  COINS: 'Pièces',
  RPG_ITEM: 'Objet du jeu',
  CLAN_POINTS: 'Points de clan',
};

/**
 * Libellé de l'état d'un salon signalé par la santé des salons, exposé par le
 * port « État » du déclencheur. Les clés sont celles de `channel:health-alert`.
 */
export const CHANNEL_HEALTH_STATUS_LABELS                         = {
  OVERLOADED: 'Surchargé',
  UNDERUSED: 'Peu utilisé',
  DEAD: 'Inactif',
};

/**
 * Libellé affiché des types de sanction, exposé par le port « Type » des
 * déclencheurs de sanction. Les clés sont celles des événements
 * `sanction:applied` et `sanction:revoked`.
 */
export const SANCTION_TYPE_LABELS                         = {
  WARN: 'Avertissement',
  TIMEOUT: 'Exclusion temporaire',
  KICK: 'Expulsion',
  TEMP_BAN: 'Bannissement temporaire',
  BAN: 'Bannissement',
  SOFTBAN: 'Softban',
  JAIL: 'Quarantaine (Jail)',
  UNBAN: 'Débannissement',
  UNJAIL: 'Levée de quarantaine',
  UNTIMEOUT: "Retrait d'exclusion temporaire",
};

/**
 * Libellé affiché des décisions sur une suggestion, exposé par le port
 * « Décision ». Les clés sont celles de l'événement `suggestion:resolved`.
 */
export const SUGGESTION_STATUS_LABELS                         = {
  PENDING: 'En attente',
  APPROVED: 'Approuvée',
  IN_PROGRESS: 'En cours',
  REJECTED: 'Refusée',
  IMPLEMENTED: 'Implémentée',
};

/**
 * Libellé affiché du motif de retrait d'un message à la une, exposé par le port
 * « Motif ». Les clés sont celles de l'événement `starboard:removed`.
 */
export const STARBOARD_REMOVAL_LABELS                         = {
  BELOW_THRESHOLD: 'Score repassé sous le seuil',
  STAFF: 'Retiré par le staff',
  GUARD: 'Garde-fou (auteur exclu, salon NSFW)',
  SOURCE_DELETED: "Message d'origine supprimé",
};

/**
 * Libellé affiché de la décision d'un appel de sanction, exposé par le port
 * « Décision ». Les clés sont celles de l'événement `ban-appeal:decided`.
 */
export const BAN_APPEAL_DECISION_LABELS                         = {
  ACCEPTED: 'Accepté',
  DENIED: 'Refusé',
  DENIED_PERMANENT: 'Refusé définitivement',
};

const EXEC_IN          = { id: 'exec', label: '', type: 'Exec' };
const EXEC_OUT          = { id: 'next', label: '', type: 'Exec' };

/** Éléments optionnels d'un embed (images en https), communs au salon et au MP. */
const EMBED_EXTRA_INPUTS            = [
  { id: 'thumbnail', label: T.EMBED_EXTRA_INPUTS_THUMBNAIL_LABEL, type: 'String', optional: true },
  { id: 'image', label: T.EMBED_EXTRA_INPUTS_IMAGE_LABEL, type: 'String', optional: true },
  { id: 'footer', label: T.EMBED_EXTRA_INPUTS_FOOTER_LABEL, type: 'String', optional: true },
  { id: 'footerIcon', label: T.EMBED_EXTRA_INPUTS_FOOTER_ICON_LABEL, type: 'String', optional: true },
];

// ============================================================================
// DÉCLENCHEURS - sans entrée d'exécution, ils démarrent le graphe
// ============================================================================

/** Réglage du déclencheur qui restreint les salons écoutés. */
export const TRIGGER_CHANNEL_FILTER_KEY = 'channelIds';

/**
 * Filtre de salons des déclencheurs fréquents. Appliqué par le bot avant de
 * lancer quoi que ce soit : filtrer par une condition revenait à exécuter et
 * enregistrer l'automatisation pour chaque message du serveur, puis à
 * l'arrêter à la première étape.
 */
const CHANNEL_FILTER_FIELD                 = {
  key: TRIGGER_CHANNEL_FILTER_KEY,
  label: T.CHANNEL_FILTER_FIELD_LABEL,
  type: 'channels',
  placeholder: T.CHANNEL_FILTER_FIELD_PLACEHOLDER,
};

/** Réglage du déclencheur qui restreint les rôles écoutés. */
export const TRIGGER_ROLE_FILTER_KEY = 'roleIds';

/**
 * Filtre de rôles des déclencheurs « Rôle attribué » et « Rôle retiré ».
 * Appliqué par le bot avant de lancer quoi que ce soit, comme le filtre de
 * salons. Une condition sur le rôle ne suffit pas : elle s'évalue après le
 * comptage de la limite par membre, et un autre rôle donné en même temps
 * consommerait la limite à la place du rôle visé.
 */
const ROLE_FILTER_FIELD                 = {
  key: TRIGGER_ROLE_FILTER_KEY,
  label: T.ROLE_FILTER_FIELD_LABEL,
  type: 'roles',
  placeholder: T.ROLE_FILTER_FIELD_PLACEHOLDER,
};

/** Réglages des déclencheurs de réaction qui restreignent les messages et émojis écoutés. */
export const TRIGGER_MESSAGE_FILTER_KEY = 'messages';
export const TRIGGER_EMOJI_FILTER_KEY = 'emojis';

/**
 * Portée d'un délai de récupération : le membre, le salon ou le serveur du
 * déclencheur. Lue sur ses sorties, la portée ne demande aucun fil.
 */
export const COOLDOWN_SCOPES = ['member', 'channel', 'guild']         ;

export const COOLDOWN_SCOPE_LABELS                                = {
  member: T.COOLDOWN_SCOPE_LABELS_MEMBER,
  channel: T.COOLDOWN_SCOPE_LABELS_CHANNEL,
  guild: T.COOLDOWN_SCOPE_LABELS_GUILD,
};

/** Un an : au-delà, un délai de récupération n'en est plus un. */
export const MAX_COOLDOWN_SECONDS = 31_536_000;

/** Dix ans : au-delà, aucun membre n'atteindra le seuil. */
export const MAX_MEMBER_DAYS = 3650;

/**
 * Palier des déclencheurs « N messages » et « N heures de vocal ». Le bot
 * publie l'avant et l'après de chaque cumul ; le workflow part quand le palier
 * tombe entre les deux, donc une seule fois par membre.
 */
export const TRIGGER_THRESHOLD_KEY = 'threshold';

/**
 * Déclencheurs qui ne viennent pas d'un événement : un balayage périodique
 * cherche les membres dont le seuil est tombé (cf. `memberDays.ts` du bot).
 * La valeur nomme la date de référence comptée.
 */
export const MEMBER_DAYS_TRIGGERS = {
  OnMemberTenure: 'joined',
  OnMemberInactive: 'lastMessage',
}                                                            ;

export function isMemberDaysTrigger(type        )                            {
  return Object.hasOwn(MEMBER_DAYS_TRIGGERS, type);
}

export function isCooldownScope(value         )                         {
  return typeof value === 'string' && (COOLDOWN_SCOPES                     ).includes(value);
}

/** Nombre maximal de caractères d'un nom de variable. */
export const MAX_VARIABLE_NAME_LENGTH = 50;

/** Nom de variable tel qu'il est rangé : sans espaces autour, en minuscules. */
export function normalizeVariableName(raw         )         {
  return typeof raw === 'string' ? raw.trim().toLowerCase().slice(0, MAX_VARIABLE_NAME_LENGTH) : '';
}

/**
 * Filtres des déclencheurs de réaction, appliqués par le bot avant de lancer
 * quoi que ce soit, comme le filtre de salons : un rôle-réaction posé sur un
 * seul message s'exécutait sinon, et s'enregistrait, à chaque réaction du
 * serveur. Ce sont des textes libres, relus par `parseMessageFilter` et
 * `parseEmojiFilter`, pour accepter un lien copié depuis Discord ou un émoji
 * collé tel quel.
 */
const MESSAGE_FILTER_FIELD                 = {
  key: TRIGGER_MESSAGE_FILTER_KEY,
  label: T.MESSAGE_FILTER_FIELD_LABEL,
  type: 'text',
  placeholder: T.MESSAGE_FILTER_FIELD_PLACEHOLDER,
};

const EMOJI_FILTER_FIELD                 = {
  key: TRIGGER_EMOJI_FILTER_KEY,
  label: T.EMOJI_FILTER_FIELD_LABEL,
  type: 'text',
  placeholder: T.EMOJI_FILTER_FIELD_PLACEHOLDER,
};

/**
 * Événement du déclencheur « Clic sur un bouton ». Comme la planification, il
 * ne passe pas par le bus : le clic lance les workflows lui-même, pour attendre
 * leur issue avant de répondre au membre.
 */
export const BUTTON_CLICK_EVENT = 'button:click';

/** Réglage du déclencheur « Clic sur un bouton » qui restreint les boutons écoutés. */
export const TRIGGER_BUTTON_FILTER_KEY = 'buttonKeys';

const BUTTON_FILTER_FIELD                 = {
  key: TRIGGER_BUTTON_FILTER_KEY,
  label: T.BUTTON_FILTER_FIELD_LABEL,
  type: 'text',
  placeholder: T.BUTTON_FILTER_FIELD_PLACEHOLDER,
};

/**
 * Boutons posés sous un message envoyé par une automatisation : un par ligne,
 * « Libellé | clé | réponse privée ». Le clic lance les automatisations
 * « Clic sur un bouton » qui écoutent cette clé ; la réponse n'est montrée
 * qu'une fois qu'elles ont réussi.
 */
const BUTTONS_FIELD                 = {
  key: 'buttons',
  label: T.BUTTONS_FIELD_LABEL,
  type: 'textarea',
  placeholder: T.BUTTONS_FIELD_PLACEHOLDER,
  defaultValue: '',
};

/** Longueur maximale d'une clé de bouton, pour tenir dans l'identifiant Discord. */
export const MAX_BUTTON_KEY_LENGTH = 32;

/**
 * Clé comparable d'un bouton : minuscules, sans accents, mots reliés par des
 * tirets. Appliquée à l'envoi comme au filtre du déclencheur, pour que
 * « S'inscrire » saisi d'un côté retrouve « s-inscrire » de l'autre.
 */
export function normalizeButtonKey(raw        )         {
  return raw
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .slice(0, MAX_BUTTON_KEY_LENGTH)
    .replace(/^-+|-+$/g, '');
}

/** Clés d'un filtre saisi à la main, séparées par des virgules, points-virgules ou lignes. */
export function parseButtonKeyFilter(text        )           {
  return [...new Set(text.split(/[,;\n]+/).map(normalizeButtonKey).filter(Boolean))];
}

const REACTION_OUTPUTS            = [
  EXEC_OUT,
  { id: 'member', label: T.REACTION_OUTPUTS_MEMBER_LABEL, type: 'Member' },
  { id: 'emoji', label: T.REACTION_OUTPUTS_EMOJI_LABEL, type: 'String' },
  { id: 'channel', label: T.REACTION_OUTPUTS_CHANNEL_LABEL, type: 'Channel' },
  { id: 'message', label: T.REACTION_OUTPUTS_MESSAGE_LABEL, type: 'Message' },
  { id: 'author', label: T.REACTION_OUTPUTS_AUTHOR_LABEL, type: 'Member' },
];

const TRIGGERS            = [
  {
    type: 'OnMemberJoin',
    label: T.BLOCK_ON_MEMBER_JOIN_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_MEMBER_JOIN_DESCRIPTION,
    event: 'member:join',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'member', label: T.BLOCK_ON_MEMBER_JOIN_OUTPUT_MEMBER_LABEL, type: 'Member' }],
  },
  {
    type: 'OnMemberLeave',
    label: T.BLOCK_ON_MEMBER_LEAVE_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_MEMBER_LEAVE_DESCRIPTION,
    event: 'member:leave',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'member', label: T.BLOCK_ON_MEMBER_LEAVE_OUTPUT_MEMBER_LABEL, type: 'Member' }],
  },
  {
    type: 'OnRoleAdded',
    label: T.BLOCK_ON_ROLE_ADDED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_ROLE_ADDED_DESCRIPTION,
    event: 'member:role-added',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_ROLE_ADDED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'role', label: T.BLOCK_ON_ROLE_ADDED_OUTPUT_ROLE_LABEL, type: 'Role' },
    ],
    config: [ROLE_FILTER_FIELD],
  },
  {
    type: 'OnRoleRemoved',
    label: T.BLOCK_ON_ROLE_REMOVED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_ROLE_REMOVED_DESCRIPTION,
    event: 'member:role-removed',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_ROLE_REMOVED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'role', label: T.BLOCK_ON_ROLE_REMOVED_OUTPUT_ROLE_LABEL, type: 'Role' },
    ],
    config: [ROLE_FILTER_FIELD],
  },
  {
    type: 'OnMessageSend',
    label: T.BLOCK_ON_MESSAGE_SEND_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_MESSAGE_SEND_DESCRIPTION,
    event: 'message:new',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'message', label: T.BLOCK_ON_MESSAGE_SEND_OUTPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'member', label: T.BLOCK_ON_MESSAGE_SEND_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_MESSAGE_SEND_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnReactionAdd',
    label: T.BLOCK_ON_REACTION_ADD_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_REACTION_ADD_DESCRIPTION,
    event: 'reaction:add',
    inputs: [],
    outputs: REACTION_OUTPUTS,
    config: [CHANNEL_FILTER_FIELD, MESSAGE_FILTER_FIELD, EMOJI_FILTER_FIELD],
  },
  {
    type: 'OnReactionRemove',
    label: T.BLOCK_ON_REACTION_REMOVE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_REACTION_REMOVE_DESCRIPTION,
    event: 'reaction:remove',
    inputs: [],
    outputs: REACTION_OUTPUTS,
    config: [CHANNEL_FILTER_FIELD, MESSAGE_FILTER_FIELD, EMOJI_FILTER_FIELD],
  },
  {
    type: 'OnButtonClick',
    label: T.BLOCK_ON_BUTTON_CLICK_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_BUTTON_CLICK_DESCRIPTION,
    event: BUTTON_CLICK_EVENT,
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_BUTTON_CLICK_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'button', label: T.BLOCK_ON_BUTTON_CLICK_OUTPUT_BUTTON_LABEL, type: 'String' },
      { id: 'label', label: T.BLOCK_ON_BUTTON_CLICK_OUTPUT_LABEL_LABEL, type: 'String' },
      { id: 'channel', label: T.BLOCK_ON_BUTTON_CLICK_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'message', label: T.BLOCK_ON_BUTTON_CLICK_OUTPUT_MESSAGE_LABEL, type: 'Message' },
    ],
    config: [CHANNEL_FILTER_FIELD, BUTTON_FILTER_FIELD],
  },
  {
    type: 'OnVoiceJoin',
    label: T.BLOCK_ON_VOICE_JOIN_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_VOICE_JOIN_DESCRIPTION,
    event: 'voice:join',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_VOICE_JOIN_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_VOICE_JOIN_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnVoiceLeave',
    label: T.BLOCK_ON_VOICE_LEAVE_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_VOICE_LEAVE_DESCRIPTION,
    event: 'voice:leave',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_VOICE_LEAVE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_VOICE_LEAVE_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'minutes', label: T.BLOCK_ON_VOICE_LEAVE_OUTPUT_MINUTES_LABEL, type: 'Number' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnTicketCreated',
    label: T.BLOCK_ON_TICKET_CREATED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_CREATED_DESCRIPTION,
    event: 'ticket:created',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_CREATED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_CREATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'subject', label: T.BLOCK_ON_TICKET_CREATED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'ticketType', label: T.BLOCK_ON_TICKET_CREATED_OUTPUT_TICKET_TYPE_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnTicketClosed',
    label: T.BLOCK_ON_TICKET_CLOSED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_CLOSED_DESCRIPTION,
    event: 'ticket:closed',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'closedBy', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_CLOSED_BY_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'subject', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'ticketType', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_TICKET_TYPE_LABEL, type: 'String' },
      { id: 'minutes', label: T.BLOCK_ON_TICKET_CLOSED_OUTPUT_MINUTES_LABEL, type: 'Number' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnTicketRated',
    label: T.BLOCK_ON_TICKET_RATED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_RATED_DESCRIPTION,
    event: 'ticket:rated',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_RATED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_TICKET_RATED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_RATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'rating', label: T.BLOCK_ON_TICKET_RATED_OUTPUT_RATING_LABEL, type: 'Number' },
      { id: 'subject', label: T.BLOCK_ON_TICKET_RATED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'ticketType', label: T.BLOCK_ON_TICKET_RATED_OUTPUT_TICKET_TYPE_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    /**
     * Le membre n'est fourni que si Discord a garanti son identité (fenêtre
     * sur Discord, ou connexion Discord sur la page publique) : un formulaire
     * sans connexion laisse le navigateur déclarer l'identifiant qu'il veut,
     * et une automatisation qui donne un rôle le donnerait à n'importe qui.
     */
    type: 'OnFormSubmitted',
    label: T.BLOCK_ON_FORM_SUBMITTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_FORM_SUBMITTED_DESCRIPTION,
    event: 'form:submitted',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_FORM_SUBMITTED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'formName', label: T.BLOCK_ON_FORM_SUBMITTED_OUTPUT_FORM_NAME_LABEL, type: 'String' },
      { id: 'answers', label: T.BLOCK_ON_FORM_SUBMITTED_OUTPUT_ANSWERS_LABEL, type: 'String' },
      { id: 'authorName', label: T.BLOCK_ON_FORM_SUBMITTED_OUTPUT_AUTHOR_NAME_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnSuggestionCreated',
    label: T.BLOCK_ON_SUGGESTION_CREATED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SUGGESTION_CREATED_DESCRIPTION,
    event: 'suggestion:created',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SUGGESTION_CREATED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'content', label: T.BLOCK_ON_SUGGESTION_CREATED_OUTPUT_CONTENT_LABEL, type: 'String' },
      { id: 'title', label: T.BLOCK_ON_SUGGESTION_CREATED_OUTPUT_TITLE_LABEL, type: 'String' },
      { id: 'category', label: T.BLOCK_ON_SUGGESTION_CREATED_OUTPUT_CATEGORY_LABEL, type: 'String' },
      { id: 'channel', label: T.BLOCK_ON_SUGGESTION_CREATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'message', label: T.BLOCK_ON_SUGGESTION_CREATED_OUTPUT_MESSAGE_LABEL, type: 'Message' },
    ],
  },
  {
    type: 'OnSuggestionThresholdReached',
    label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_DESCRIPTION,
    event: 'suggestion:threshold-reached',
    module: 'suggestions',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'content', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_CONTENT_LABEL, type: 'String' },
      { id: 'title', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_TITLE_LABEL, type: 'String' },
      { id: 'category', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_CATEGORY_LABEL, type: 'String' },
      { id: 'upvotes', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_UPVOTES_LABEL, type: 'Number' },
      { id: 'downvotes', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_DOWNVOTES_LABEL, type: 'Number' },
      { id: 'threshold', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_THRESHOLD_LABEL, type: 'Number' },
      { id: 'message', label: T.BLOCK_ON_SUGGESTION_THRESHOLD_REACHED_OUTPUT_MESSAGE_LABEL, type: 'Message' },
    ],
  },
  {
    type: 'OnSuggestionResolved',
    label: T.BLOCK_ON_SUGGESTION_RESOLVED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SUGGESTION_RESOLVED_DESCRIPTION,
    event: 'suggestion:resolved',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'content', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_CONTENT_LABEL, type: 'String' },
      { id: 'response', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_RESPONSE_LABEL, type: 'String' },
      { id: 'title', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_TITLE_LABEL, type: 'String' },
      { id: 'category', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_CATEGORY_LABEL, type: 'String' },
      { id: 'statusLabel', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_STATUS_LABEL_LABEL, type: 'String' },
      { id: 'previousStatusLabel', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_PREVIOUS_STATUS_LABEL_LABEL, type: 'String' },
      { id: 'upvotes', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_UPVOTES_LABEL, type: 'Number' },
      { id: 'downvotes', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_DOWNVOTES_LABEL, type: 'Number' },
      { id: 'isApproved', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_IS_APPROVED_LABEL, type: 'Boolean' },
      { id: 'isInProgress', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_IS_IN_PROGRESS_LABEL, type: 'Boolean' },
      { id: 'isRejected', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_IS_REJECTED_LABEL, type: 'Boolean' },
      { id: 'isImplemented', label: T.BLOCK_ON_SUGGESTION_RESOLVED_OUTPUT_IS_IMPLEMENTED_LABEL, type: 'Boolean' },
    ],
  },
  {
    /**
     * Les booléens servent aux conditions « la sanction est … », comme pour les
     * mini-jeux. Le port `type` garde le code brut (`BAN`, `TEMP_BAN`…) : des
     * workflows enregistrés le comparent déjà à ces valeurs, et le traduire
     * les ferait échouer sans bruit. `isBan` couvre aussi le bannissement
     * temporaire, que la durée distingue.
     */
    type: 'OnSanctionApplied',
    label: T.BLOCK_ON_SANCTION_APPLIED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SANCTION_APPLIED_DESCRIPTION,
    event: 'sanction:applied',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'moderator', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_MODERATOR_LABEL, type: 'Member' },
      { id: 'typeLabel', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_TYPE_LABEL_LABEL, type: 'String' },
      { id: 'reason', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'minutes', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_MINUTES_LABEL, type: 'Number' },
      { id: 'isWarn', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_IS_WARN_LABEL, type: 'Boolean' },
      { id: 'isTimeout', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_IS_TIMEOUT_LABEL, type: 'Boolean' },
      { id: 'isKick', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_IS_KICK_LABEL, type: 'Boolean' },
      { id: 'isBan', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_IS_BAN_LABEL, type: 'Boolean' },
      { id: 'isSoftban', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_IS_SOFTBAN_LABEL, type: 'Boolean' },
      { id: 'type', label: T.BLOCK_ON_SANCTION_APPLIED_OUTPUT_TYPE_LABEL, type: 'String' },
    ],
  },
  {
    /**
     * Seul déclencheur qui ne vient pas du bus : un balayage passe chaque
     * minute et lance les workflows planifiés dont le motif tombe. Le nom
     * d'événement ci-dessous ne sert donc qu'à indexer la table, il n'est
     * jamais publié - s'y abonner ne recevrait rien.
     */
    type: 'OnSchedule',
    label: T.BLOCK_ON_SCHEDULE_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_SCHEDULE_DESCRIPTION,
    event: 'schedule:fired',
    inputs: [],
    outputs: [EXEC_OUT],
    config: [
      { key: 'cron', label: T.BLOCK_ON_SCHEDULE_CONFIG_CRON_LABEL, type: 'text', defaultValue: '0 9 * * *', placeholder: '0 9 * * *' },
    ],
  },
  {
    type: 'OnGiveawayEntry',
    label: T.BLOCK_ON_GIVEAWAY_ENTRY_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_GIVEAWAY_ENTRY_DESCRIPTION,
    event: 'giveaway:entry',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_GIVEAWAY_ENTRY_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'prize', label: T.BLOCK_ON_GIVEAWAY_ENTRY_OUTPUT_PRIZE_LABEL, type: 'String' },
      { id: 'participants', label: T.BLOCK_ON_GIVEAWAY_ENTRY_OUTPUT_PARTICIPANTS_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnGiveawayWinner',
    label: T.BLOCK_ON_GIVEAWAY_WINNER_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_GIVEAWAY_WINNER_DESCRIPTION,
    event: 'giveaway:winner',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_GIVEAWAY_WINNER_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'prize', label: T.BLOCK_ON_GIVEAWAY_WINNER_OUTPUT_PRIZE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnGiveawayEnded',
    label: T.BLOCK_ON_GIVEAWAY_ENDED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_GIVEAWAY_ENDED_DESCRIPTION,
    event: 'giveaway:ended',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'prize', label: T.BLOCK_ON_GIVEAWAY_ENDED_OUTPUT_PRIZE_LABEL, type: 'String' },
      { id: 'participants', label: T.BLOCK_ON_GIVEAWAY_ENDED_OUTPUT_PARTICIPANTS_LABEL, type: 'Number' },
      { id: 'winners', label: T.BLOCK_ON_GIVEAWAY_ENDED_OUTPUT_WINNERS_LABEL, type: 'Number' },
    ],
  },
  {
    /**
     * Les deux booléens servent aux conditions « le jeu est … » : comparer le
     * port texte à un libellé fixe ne se relirait pas, la décompilation prenant
     * toute valeur saisie pour celle de l'utilisateur.
     */
    type: 'OnFunGameWon',
    label: T.BLOCK_ON_FUN_GAME_WON_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_FUN_GAME_WON_DESCRIPTION,
    event: 'fun:game-won',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'message', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'game', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_GAME_LABEL, type: 'String' },
      { id: 'answer', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_ANSWER_LABEL, type: 'String' },
      { id: 'isGuessNumber', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_IS_GUESS_NUMBER_LABEL, type: 'Boolean' },
      { id: 'isEmojiRiddle', label: T.BLOCK_ON_FUN_GAME_WON_OUTPUT_IS_EMOJI_RIDDLE_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnReputationGiven',
    label: T.BLOCK_ON_REPUTATION_GIVEN_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_REPUTATION_GIVEN_DESCRIPTION,
    event: 'reputation:given',
    module: 'reputation',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_REPUTATION_GIVEN_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'receiver', label: T.BLOCK_ON_REPUTATION_GIVEN_OUTPUT_RECEIVER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_REPUTATION_GIVEN_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'reason', label: T.BLOCK_ON_REPUTATION_GIVEN_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'reputation', label: T.BLOCK_ON_REPUTATION_GIVEN_OUTPUT_REPUTATION_LABEL, type: 'Number' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnReputationReceived',
    label: T.BLOCK_ON_REPUTATION_RECEIVED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_REPUTATION_RECEIVED_DESCRIPTION,
    event: 'reputation:given',
    module: 'reputation',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_REPUTATION_RECEIVED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'giver', label: T.BLOCK_ON_REPUTATION_RECEIVED_OUTPUT_GIVER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_REPUTATION_RECEIVED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'reason', label: T.BLOCK_ON_REPUTATION_RECEIVED_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'reputation', label: T.BLOCK_ON_REPUTATION_RECEIVED_OUTPUT_REPUTATION_LABEL, type: 'Number' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnMemberBirthday',
    label: T.BLOCK_ON_MEMBER_BIRTHDAY_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_BIRTHDAY_DESCRIPTION,
    event: 'member:birthday',
    module: 'birthdays',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'member', label: T.BLOCK_ON_MEMBER_BIRTHDAY_OUTPUT_MEMBER_LABEL, type: 'Member' }],
  },
  {
    type: 'OnStarboardFeatured',
    label: T.BLOCK_ON_STARBOARD_FEATURED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STARBOARD_FEATURED_DESCRIPTION,
    event: 'starboard:featured',
    module: 'starboard',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_STARBOARD_FEATURED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_STARBOARD_FEATURED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'score', label: T.BLOCK_ON_STARBOARD_FEATURED_OUTPUT_SCORE_LABEL, type: 'Number' },
      { id: 'featuredCount', label: T.BLOCK_ON_STARBOARD_FEATURED_OUTPUT_FEATURED_COUNT_LABEL, type: 'Number' },
      { id: 'messageUrl', label: T.BLOCK_ON_STARBOARD_FEATURED_OUTPUT_MESSAGE_URL_LABEL, type: 'String' },
      { id: 'starMessageUrl', label: T.BLOCK_ON_STARBOARD_FEATURED_OUTPUT_STAR_MESSAGE_URL_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnStarboardRemoved',
    label: T.BLOCK_ON_STARBOARD_REMOVED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STARBOARD_REMOVED_DESCRIPTION,
    event: 'starboard:removed',
    module: 'starboard',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_STARBOARD_REMOVED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_STARBOARD_REMOVED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'score', label: T.BLOCK_ON_STARBOARD_REMOVED_OUTPUT_SCORE_LABEL, type: 'Number' },
      { id: 'reason', label: T.BLOCK_ON_STARBOARD_REMOVED_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'isStaffRemoval', label: T.BLOCK_ON_STARBOARD_REMOVED_OUTPUT_IS_STAFF_REMOVAL_LABEL, type: 'Boolean' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnSeasonStarted',
    label: T.BLOCK_ON_SEASON_STARTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SEASON_STARTED_DESCRIPTION,
    event: 'season:started',
    module: 'seasons',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'season', label: T.BLOCK_ON_SEASON_STARTED_OUTPUT_SEASON_LABEL, type: 'String' },
      { id: 'number', label: T.BLOCK_ON_SEASON_STARTED_OUTPUT_NUMBER_LABEL, type: 'Number' },
    ],
  },
  {
    /**
     * `member` porte le premier du classement : les actions du catalogue
     * s'adressent à un membre. Personne de classé, ou un premier parti du
     * serveur : rien ne part, aucune action n'aurait qui nommer.
     */
    type: 'OnSeasonEnded',
    label: T.BLOCK_ON_SEASON_ENDED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SEASON_ENDED_DESCRIPTION,
    event: 'season:ended',
    module: 'seasons',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SEASON_ENDED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'season', label: T.BLOCK_ON_SEASON_ENDED_OUTPUT_SEASON_LABEL, type: 'String' },
      { id: 'number', label: T.BLOCK_ON_SEASON_ENDED_OUTPUT_NUMBER_LABEL, type: 'Number' },
      { id: 'participants', label: T.BLOCK_ON_SEASON_ENDED_OUTPUT_PARTICIPANTS_LABEL, type: 'Number' },
      { id: 'winnerXp', label: T.BLOCK_ON_SEASON_ENDED_OUTPUT_WINNER_XP_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnTournamentStarted',
    label: T.BLOCK_ON_TOURNAMENT_STARTED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_TOURNAMENT_STARTED_DESCRIPTION,
    event: 'tournament:started',
    module: 'tournaments',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'tournament', label: T.BLOCK_ON_TOURNAMENT_STARTED_OUTPUT_TOURNAMENT_LABEL, type: 'String' },
      { id: 'participants', label: T.BLOCK_ON_TOURNAMENT_STARTED_OUTPUT_PARTICIPANTS_LABEL, type: 'Number' },
      { id: 'link', label: T.BLOCK_ON_TOURNAMENT_STARTED_OUTPUT_LINK_LABEL, type: 'String' },
    ],
  },
  {
    /**
     * Le membre est le vainqueur : sans lui (nom libre d'une équipe ou d'un invité),
     * rien ne part, les actions n'auraient personne à nommer.
     */
    type: 'OnTournamentMatchPlayed',
    label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_DESCRIPTION,
    event: 'tournament:match-played',
    module: 'tournaments',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'tournament', label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_OUTPUT_TOURNAMENT_LABEL, type: 'String' },
      { id: 'match', label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_OUTPUT_MATCH_LABEL, type: 'Number' },
      { id: 'opponents', label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_OUTPUT_OPPONENTS_LABEL, type: 'String' },
      { id: 'score', label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_OUTPUT_SCORE_LABEL, type: 'String' },
      { id: 'link', label: T.BLOCK_ON_TOURNAMENT_MATCH_PLAYED_OUTPUT_LINK_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnTournamentFinished',
    label: T.BLOCK_ON_TOURNAMENT_FINISHED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TOURNAMENT_FINISHED_DESCRIPTION,
    event: 'tournament:finished',
    module: 'tournaments',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TOURNAMENT_FINISHED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'tournament', label: T.BLOCK_ON_TOURNAMENT_FINISHED_OUTPUT_TOURNAMENT_LABEL, type: 'String' },
      { id: 'participants', label: T.BLOCK_ON_TOURNAMENT_FINISHED_OUTPUT_PARTICIPANTS_LABEL, type: 'Number' },
      { id: 'link', label: T.BLOCK_ON_TOURNAMENT_FINISHED_OUTPUT_LINK_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnQuestCompleted',
    label: T.BLOCK_ON_QUEST_COMPLETED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_QUEST_COMPLETED_DESCRIPTION,
    event: 'quest:completed',
    module: 'quests',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_QUEST_COMPLETED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'quest', label: T.BLOCK_ON_QUEST_COMPLETED_OUTPUT_QUEST_LABEL, type: 'String' },
      { id: 'coins', label: T.BLOCK_ON_QUEST_COMPLETED_OUTPUT_COINS_LABEL, type: 'Number' },
      { id: 'xp', label: T.BLOCK_ON_QUEST_COMPLETED_OUTPUT_XP_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnLevelUp',
    label: T.BLOCK_ON_LEVEL_UP_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_LEVEL_UP_DESCRIPTION,
    event: 'level:up',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_LEVEL_UP_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'level', label: T.BLOCK_ON_LEVEL_UP_OUTPUT_LEVEL_LABEL, type: 'Number' },
    ],
  },
  {
    /**
     * Le port `member` porte le premier vainqueur, pas le camp entier : les
     * actions du catalogue s'adressent à un membre, et un port `List` ne
     * saurait pas les alimenter. Le décompte reste disponible à côté pour les
     * paris à plusieurs.
     */
    type: 'OnBetResolved',
    label: T.BLOCK_ON_BET_RESOLVED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_BET_RESOLVED_DESCRIPTION,
    event: 'bet:resolved',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_BET_RESOLVED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'subject', label: T.BLOCK_ON_BET_RESOLVED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'side', label: T.BLOCK_ON_BET_RESOLVED_OUTPUT_SIDE_LABEL, type: 'String' },
      { id: 'netGain', label: T.BLOCK_ON_BET_RESOLVED_OUTPUT_NET_GAIN_LABEL, type: 'Number' },
      { id: 'pot', label: T.BLOCK_ON_BET_RESOLVED_OUTPUT_POT_LABEL, type: 'Number' },
      { id: 'winnerCount', label: T.BLOCK_ON_BET_RESOLVED_OUTPUT_WINNER_COUNT_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnBetRefunded',
    label: T.BLOCK_ON_BET_REFUNDED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_BET_REFUNDED_DESCRIPTION,
    event: 'bet:refunded',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'subject', label: T.BLOCK_ON_BET_REFUNDED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'reason', label: T.BLOCK_ON_BET_REFUNDED_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'refunded', label: T.BLOCK_ON_BET_REFUNDED_OUTPUT_REFUNDED_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnClanDebtOpened',
    label: T.BLOCK_ON_CLAN_DEBT_OPENED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_CLAN_DEBT_OPENED_DESCRIPTION,
    event: 'clan:debt-opened',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_CLAN_DEBT_OPENED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'amount', label: T.BLOCK_ON_CLAN_DEBT_OPENED_OUTPUT_AMOUNT_LABEL, type: 'Number' },
      { id: 'total', label: T.BLOCK_ON_CLAN_DEBT_OPENED_OUTPUT_TOTAL_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnClanDebtCleared',
    label: T.BLOCK_ON_CLAN_DEBT_CLEARED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_CLAN_DEBT_CLEARED_DESCRIPTION,
    event: 'clan:debt-cleared',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_CLAN_DEBT_CLEARED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'repaid', label: T.BLOCK_ON_CLAN_DEBT_CLEARED_OUTPUT_REPAID_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnMessageDelete',
    label: T.BLOCK_ON_MESSAGE_DELETE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MESSAGE_DELETE_DESCRIPTION,
    event: 'message:delete',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MESSAGE_DELETE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_MESSAGE_DELETE_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'content', label: T.BLOCK_ON_MESSAGE_DELETE_OUTPUT_CONTENT_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnAutoModTriggered',
    label: T.BLOCK_ON_AUTO_MOD_TRIGGERED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_AUTO_MOD_TRIGGERED_DESCRIPTION,
    event: 'automod:triggered',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_AUTO_MOD_TRIGGERED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_AUTO_MOD_TRIGGERED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'rule', label: T.BLOCK_ON_AUTO_MOD_TRIGGERED_OUTPUT_RULE_LABEL, type: 'String' },
      { id: 'action', label: T.BLOCK_ON_AUTO_MOD_TRIGGERED_OUTPUT_ACTION_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnAegisAlert',
    label: T.BLOCK_ON_AEGIS_ALERT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_AEGIS_ALERT_DESCRIPTION,
    event: 'aegis:alert',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'categoryLabel', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_CATEGORY_LABEL_LABEL, type: 'String' },
      { id: 'score', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_SCORE_LABEL, type: 'Number' },
      { id: 'isToxic', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_IS_TOXIC_LABEL, type: 'Boolean' },
      { id: 'isHarassment', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_IS_HARASSMENT_LABEL, type: 'Boolean' },
      { id: 'isConflict', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_IS_CONFLICT_LABEL, type: 'Boolean' },
      { id: 'isDistress', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_IS_DISTRESS_LABEL, type: 'Boolean' },
      { id: 'isAutomatic', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_IS_AUTOMATIC_LABEL, type: 'Boolean' },
      { id: 'category', label: T.BLOCK_ON_AEGIS_ALERT_OUTPUT_CATEGORY_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnVerificationPassed',
    label: T.BLOCK_ON_VERIFICATION_PASSED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_VERIFICATION_PASSED_DESCRIPTION,
    event: 'verification:passed',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_VERIFICATION_PASSED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'methodLabel', label: T.BLOCK_ON_VERIFICATION_PASSED_OUTPUT_METHOD_LABEL_LABEL, type: 'String' },
      { id: 'isCaptcha', label: T.BLOCK_ON_VERIFICATION_PASSED_OUTPUT_IS_CAPTCHA_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnSanctionRevoked',
    label: T.BLOCK_ON_SANCTION_REVOKED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SANCTION_REVOKED_DESCRIPTION,
    event: 'sanction:revoked',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SANCTION_REVOKED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'typeLabel', label: T.BLOCK_ON_SANCTION_REVOKED_OUTPUT_TYPE_LABEL_LABEL, type: 'String' },
      { id: 'isUnban', label: T.BLOCK_ON_SANCTION_REVOKED_OUTPUT_IS_UNBAN_LABEL, type: 'Boolean' },
      { id: 'isUntimeout', label: T.BLOCK_ON_SANCTION_REVOKED_OUTPUT_IS_UNTIMEOUT_LABEL, type: 'Boolean' },
      { id: 'type', label: T.BLOCK_ON_SANCTION_REVOKED_OUTPUT_TYPE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnChannelCreated',
    label: T.BLOCK_ON_CHANNEL_CREATED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_CHANNEL_CREATED_DESCRIPTION,
    event: 'channel:create',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'channel', label: T.BLOCK_ON_CHANNEL_CREATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' }],
  },
  {
    type: 'OnChannelDeleted',
    label: T.BLOCK_ON_CHANNEL_DELETED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_CHANNEL_DELETED_DESCRIPTION,
    event: 'channel:delete',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'channel', label: T.BLOCK_ON_CHANNEL_DELETED_OUTPUT_CHANNEL_LABEL, type: 'Channel' }],
  },
  {
    type: 'OnRoleCreated',
    label: T.BLOCK_ON_ROLE_CREATED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_ROLE_CREATED_DESCRIPTION,
    event: 'role:create',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'role', label: T.BLOCK_ON_ROLE_CREATED_OUTPUT_ROLE_LABEL, type: 'Role' }],
  },
  {
    type: 'OnRoleDeleted',
    label: T.BLOCK_ON_ROLE_DELETED_LABEL,
    category: 'trigger',
    description: T.BLOCK_ON_ROLE_DELETED_DESCRIPTION,
    event: 'role:delete',
    inputs: [],
    outputs: [EXEC_OUT, { id: 'role', label: T.BLOCK_ON_ROLE_DELETED_OUTPUT_ROLE_LABEL, type: 'Role' }],
  },
  {
    type: 'OnMemberInvited',
    label: T.BLOCK_ON_MEMBER_INVITED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_INVITED_DESCRIPTION,
    event: 'member:join:invite',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MEMBER_INVITED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'inviter', label: T.BLOCK_ON_MEMBER_INVITED_OUTPUT_INVITER_LABEL, type: 'Member' },
      { id: 'inviteCode', label: T.BLOCK_ON_MEMBER_INVITED_OUTPUT_INVITE_CODE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnMessageEdit',
    label: T.BLOCK_ON_MESSAGE_EDIT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MESSAGE_EDIT_DESCRIPTION,
    event: 'message:update',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'message', label: T.BLOCK_ON_MESSAGE_EDIT_OUTPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'member', label: T.BLOCK_ON_MESSAGE_EDIT_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_MESSAGE_EDIT_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'oldContent', label: T.BLOCK_ON_MESSAGE_EDIT_OUTPUT_OLD_CONTENT_LABEL, type: 'String' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnVoiceMove',
    label: T.BLOCK_ON_VOICE_MOVE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_VOICE_MOVE_DESCRIPTION,
    event: 'voice:move',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_VOICE_MOVE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_VOICE_MOVE_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'fromChannel', label: T.BLOCK_ON_VOICE_MOVE_OUTPUT_FROM_CHANNEL_LABEL, type: 'Channel' },
      { id: 'minutes', label: T.BLOCK_ON_VOICE_MOVE_OUTPUT_MINUTES_LABEL, type: 'Number' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnThreadCreated',
    label: T.BLOCK_ON_THREAD_CREATED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_THREAD_CREATED_DESCRIPTION,
    event: 'thread:create',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'thread', label: T.BLOCK_ON_THREAD_CREATED_OUTPUT_THREAD_LABEL, type: 'Channel' },
      { id: 'member', label: T.BLOCK_ON_THREAD_CREATED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_THREAD_CREATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'tags', label: T.BLOCK_ON_THREAD_CREATED_OUTPUT_TAGS_LABEL, type: 'String' },
      { id: 'isForumPost', label: T.BLOCK_ON_THREAD_CREATED_OUTPUT_IS_FORUM_POST_LABEL, type: 'Boolean' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnNicknameChanged',
    label: T.BLOCK_ON_NICKNAME_CHANGED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_NICKNAME_CHANGED_DESCRIPTION,
    event: 'member:nickname',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_NICKNAME_CHANGED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'oldNickname', label: T.BLOCK_ON_NICKNAME_CHANGED_OUTPUT_OLD_NICKNAME_LABEL, type: 'String' },
      { id: 'newNickname', label: T.BLOCK_ON_NICKNAME_CHANGED_OUTPUT_NEW_NICKNAME_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnServerTagChanged',
    label: T.BLOCK_ON_SERVER_TAG_CHANGED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SERVER_TAG_CHANGED_DESCRIPTION,
    event: 'member:tag',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SERVER_TAG_CHANGED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'newTag', label: T.BLOCK_ON_SERVER_TAG_CHANGED_OUTPUT_NEW_TAG_LABEL, type: 'String' },
      { id: 'oldTag', label: T.BLOCK_ON_SERVER_TAG_CHANGED_OUTPUT_OLD_TAG_LABEL, type: 'String' },
      { id: 'serverId', label: T.BLOCK_ON_SERVER_TAG_CHANGED_OUTPUT_SERVER_ID_LABEL, type: 'String' },
      { id: 'isOwnGuild', label: T.BLOCK_ON_SERVER_TAG_CHANGED_OUTPUT_IS_OWN_GUILD_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnMemberBoost',
    label: T.BLOCK_ON_MEMBER_BOOST_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_BOOST_DESCRIPTION,
    event: 'member:boost',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MEMBER_BOOST_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'boostCount', label: T.BLOCK_ON_MEMBER_BOOST_OUTPUT_BOOST_COUNT_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnMemberUnboost',
    label: T.BLOCK_ON_MEMBER_UNBOOST_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_UNBOOST_DESCRIPTION,
    event: 'member:unboost',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MEMBER_UNBOOST_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'boostCount', label: T.BLOCK_ON_MEMBER_UNBOOST_OUTPUT_BOOST_COUNT_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnMemberTimedOut',
    label: T.BLOCK_ON_MEMBER_TIMED_OUT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_TIMED_OUT_DESCRIPTION,
    event: 'member:timeout',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MEMBER_TIMED_OUT_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'minutes', label: T.BLOCK_ON_MEMBER_TIMED_OUT_OUTPUT_MINUTES_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnMessagePinned',
    label: T.BLOCK_ON_MESSAGE_PINNED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MESSAGE_PINNED_DESCRIPTION,
    event: 'message:pinned',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MESSAGE_PINNED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'message', label: T.BLOCK_ON_MESSAGE_PINNED_OUTPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'channel', label: T.BLOCK_ON_MESSAGE_PINNED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnInviteCreated',
    label: T.BLOCK_ON_INVITE_CREATED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_INVITE_CREATED_DESCRIPTION,
    event: 'invite:create',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_INVITE_CREATED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'inviteCode', label: T.BLOCK_ON_INVITE_CREATED_OUTPUT_INVITE_CODE_LABEL, type: 'String' },
      { id: 'channel', label: T.BLOCK_ON_INVITE_CREATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'maxUses', label: T.BLOCK_ON_INVITE_CREATED_OUTPUT_MAX_USES_LABEL, type: 'Number' },
      { id: 'hours', label: T.BLOCK_ON_INVITE_CREATED_OUTPUT_HOURS_LABEL, type: 'Number' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    /**
     * Comme la planification, ni l'un ni l'autre ne vient du bus : un balayage
     * les lance, et le nom d'événement ne sert qu'à indexer la table.
     */
    type: 'OnMemberTenure',
    label: T.BLOCK_ON_MEMBER_TENURE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_TENURE_DESCRIPTION,
    event: 'member:tenure',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MEMBER_TENURE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'days', label: T.BLOCK_ON_MEMBER_TENURE_OUTPUT_DAYS_LABEL, type: 'Number' },
    ],
    config: [
      { key: 'days', label: T.BLOCK_ON_MEMBER_TENURE_CONFIG_DAYS_LABEL, type: 'number', defaultValue: 30, min: 1, max: MAX_MEMBER_DAYS },
    ],
  },
  {
    type: 'OnMemberInactive',
    label: T.BLOCK_ON_MEMBER_INACTIVE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MEMBER_INACTIVE_DESCRIPTION,
    event: 'member:inactive',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MEMBER_INACTIVE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'days', label: T.BLOCK_ON_MEMBER_INACTIVE_OUTPUT_DAYS_LABEL, type: 'Number' },
    ],
    config: [
      { key: 'days', label: T.BLOCK_ON_MEMBER_INACTIVE_CONFIG_DAYS_LABEL, type: 'number', defaultValue: 30, min: 1, max: MAX_MEMBER_DAYS },
    ],
  },
  {
    type: 'OnMessageMilestone',
    label: T.BLOCK_ON_MESSAGE_MILESTONE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_MESSAGE_MILESTONE_DESCRIPTION,
    event: 'member:messages-counted',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_MESSAGE_MILESTONE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'messages', label: T.BLOCK_ON_MESSAGE_MILESTONE_OUTPUT_MESSAGES_LABEL, type: 'Number' },
    ],
    config: [
      { key: TRIGGER_THRESHOLD_KEY, label: T.BLOCK_ON_MESSAGE_MILESTONE_CONFIG_LABEL, type: 'number', defaultValue: 1000, min: 1, max: 10_000_000 },
    ],
  },
  {
    type: 'OnVoiceMilestone',
    label: T.BLOCK_ON_VOICE_MILESTONE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_VOICE_MILESTONE_DESCRIPTION,
    event: 'member:voice-counted',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_VOICE_MILESTONE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'hours', label: T.BLOCK_ON_VOICE_MILESTONE_OUTPUT_HOURS_LABEL, type: 'Number' },
    ],
    config: [
      { key: TRIGGER_THRESHOLD_KEY, label: T.BLOCK_ON_VOICE_MILESTONE_CONFIG_LABEL, type: 'number', defaultValue: 10, min: 1, max: 100_000 },
    ],
  },
  {
    type: 'OnChannelHealthAlert',
    label: T.BLOCK_ON_CHANNEL_HEALTH_ALERT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_CHANNEL_HEALTH_ALERT_DESCRIPTION,
    event: 'channel:health-alert',
    module: 'channel_health',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'channel', label: T.BLOCK_ON_CHANNEL_HEALTH_ALERT_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'status', label: T.BLOCK_ON_CHANNEL_HEALTH_ALERT_OUTPUT_STATUS_LABEL, type: 'String' },
      { id: 'reason', label: T.BLOCK_ON_CHANNEL_HEALTH_ALERT_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'messagesPerDay', label: T.BLOCK_ON_CHANNEL_HEALTH_ALERT_OUTPUT_MESSAGES_PER_DAY_LABEL, type: 'Number' },
      { id: 'applied', label: T.BLOCK_ON_CHANNEL_HEALTH_ALERT_OUTPUT_APPLIED_LABEL, type: 'Boolean' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnRaidFinished',
    label: T.BLOCK_ON_RAID_FINISHED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_RAID_FINISHED_DESCRIPTION,
    event: 'rpg:raid-rewarded',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_RAID_FINISHED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'boss', label: T.BLOCK_ON_RAID_FINISHED_OUTPUT_BOSS_LABEL, type: 'String' },
      { id: 'victory', label: T.BLOCK_ON_RAID_FINISHED_OUTPUT_VICTORY_LABEL, type: 'Boolean' },
      { id: 'xp', label: T.BLOCK_ON_RAID_FINISHED_OUTPUT_XP_LABEL, type: 'Number' },
      { id: 'coins', label: T.BLOCK_ON_RAID_FINISHED_OUTPUT_COINS_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnDungeonCleared',
    label: T.BLOCK_ON_DUNGEON_CLEARED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_DUNGEON_CLEARED_DESCRIPTION,
    event: 'rpg:dungeon-cleared',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_DUNGEON_CLEARED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'dungeon', label: T.BLOCK_ON_DUNGEON_CLEARED_OUTPUT_DUNGEON_LABEL, type: 'String' },
      { id: 'floors', label: T.BLOCK_ON_DUNGEON_CLEARED_OUTPUT_FLOORS_LABEL, type: 'Number' },
      { id: 'xp', label: T.BLOCK_ON_DUNGEON_CLEARED_OUTPUT_XP_LABEL, type: 'Number' },
      { id: 'coins', label: T.BLOCK_ON_DUNGEON_CLEARED_OUTPUT_COINS_LABEL, type: 'Number' },
      { id: 'firstClear', label: T.BLOCK_ON_DUNGEON_CLEARED_OUTPUT_FIRST_CLEAR_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnTicketMessage',
    label: T.BLOCK_ON_TICKET_MESSAGE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_MESSAGE_DESCRIPTION,
    event: 'ticket:message',
    module: 'tickets',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_MESSAGE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'owner', label: T.BLOCK_ON_TICKET_MESSAGE_OUTPUT_OWNER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_MESSAGE_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'fromOwner', label: T.BLOCK_ON_TICKET_MESSAGE_OUTPUT_FROM_OWNER_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnTicketClaimed',
    label: T.BLOCK_ON_TICKET_CLAIMED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_CLAIMED_DESCRIPTION,
    event: 'ticket:claimed',
    module: 'tickets',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_CLAIMED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_TICKET_CLAIMED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_CLAIMED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'subject', label: T.BLOCK_ON_TICKET_CLAIMED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'ticketType', label: T.BLOCK_ON_TICKET_CLAIMED_OUTPUT_TICKET_TYPE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnTicketUnclaimed',
    label: T.BLOCK_ON_TICKET_UNCLAIMED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_UNCLAIMED_DESCRIPTION,
    event: 'ticket:unclaimed',
    module: 'tickets',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_UNCLAIMED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_TICKET_UNCLAIMED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_UNCLAIMED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'subject', label: T.BLOCK_ON_TICKET_UNCLAIMED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'ticketType', label: T.BLOCK_ON_TICKET_UNCLAIMED_OUTPUT_TICKET_TYPE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnTicketReopened',
    label: T.BLOCK_ON_TICKET_REOPENED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TICKET_REOPENED_DESCRIPTION,
    event: 'ticket:reopened',
    module: 'tickets',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TICKET_REOPENED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'reopenedBy', label: T.BLOCK_ON_TICKET_REOPENED_OUTPUT_REOPENED_BY_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TICKET_REOPENED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'subject', label: T.BLOCK_ON_TICKET_REOPENED_OUTPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'ticketType', label: T.BLOCK_ON_TICKET_REOPENED_OUTPUT_TICKET_TYPE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnFishCaught',
    label: T.BLOCK_ON_FISH_CAUGHT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_FISH_CAUGHT_DESCRIPTION,
    event: 'rpg:fish-caught',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_FISH_CAUGHT_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'fish', label: T.BLOCK_ON_FISH_CAUGHT_OUTPUT_FISH_LABEL, type: 'String' },
      { id: 'rarity', label: T.BLOCK_ON_FISH_CAUGHT_OUTPUT_RARITY_LABEL, type: 'String' },
      { id: 'coins', label: T.BLOCK_ON_FISH_CAUGHT_OUTPUT_COINS_LABEL, type: 'Number' },
      { id: 'xp', label: T.BLOCK_ON_FISH_CAUGHT_OUTPUT_XP_LABEL, type: 'Number' },
      { id: 'newSpecies', label: T.BLOCK_ON_FISH_CAUGHT_OUTPUT_NEW_SPECIES_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnTowerClimbed',
    label: T.BLOCK_ON_TOWER_CLIMBED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TOWER_CLIMBED_DESCRIPTION,
    event: 'rpg:tower-climbed',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TOWER_CLIMBED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'floor', label: T.BLOCK_ON_TOWER_CLIMBED_OUTPUT_FLOOR_LABEL, type: 'Number' },
    ],
    config: [
      { key: TRIGGER_THRESHOLD_KEY, label: T.BLOCK_ON_TOWER_CLIMBED_CONFIG_LABEL, type: 'number', defaultValue: 10, min: 1, max: 1000 },
    ],
  },
  {
    type: 'OnCampaignChapter',
    label: T.BLOCK_ON_CAMPAIGN_CHAPTER_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_CAMPAIGN_CHAPTER_DESCRIPTION,
    event: 'rpg:campaign-chapter',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_CAMPAIGN_CHAPTER_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'chapter', label: T.BLOCK_ON_CAMPAIGN_CHAPTER_OUTPUT_CHAPTER_LABEL, type: 'String' },
      { id: 'finished', label: T.BLOCK_ON_CAMPAIGN_CHAPTER_OUTPUT_FINISHED_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnGuildBuildingBuilt',
    label: T.BLOCK_ON_GUILD_BUILDING_BUILT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_GUILD_BUILDING_BUILT_DESCRIPTION,
    event: 'rpg:guild-building',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_GUILD_BUILDING_BUILT_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'guild', label: T.BLOCK_ON_GUILD_BUILDING_BUILT_OUTPUT_GUILD_LABEL, type: 'String' },
      { id: 'building', label: T.BLOCK_ON_GUILD_BUILDING_BUILT_OUTPUT_BUILDING_LABEL, type: 'String' },
      { id: 'level', label: T.BLOCK_ON_GUILD_BUILDING_BUILT_OUTPUT_LEVEL_LABEL, type: 'Number' },
      { id: 'cost', label: T.BLOCK_ON_GUILD_BUILDING_BUILT_OUTPUT_COST_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnArenaDuel',
    label: T.BLOCK_ON_ARENA_DUEL_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_ARENA_DUEL_DESCRIPTION,
    event: 'rpg:arena-duel',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_ARENA_DUEL_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'opponent', label: T.BLOCK_ON_ARENA_DUEL_OUTPUT_OPPONENT_LABEL, type: 'Member' },
      { id: 'victory', label: T.BLOCK_ON_ARENA_DUEL_OUTPUT_VICTORY_LABEL, type: 'Boolean' },
      { id: 'rating', label: T.BLOCK_ON_ARENA_DUEL_OUTPUT_RATING_LABEL, type: 'Number' },
      { id: 'streak', label: T.BLOCK_ON_ARENA_DUEL_OUTPUT_STREAK_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnCountingMilestone',
    label: T.BLOCK_ON_COUNTING_MILESTONE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_COUNTING_MILESTONE_DESCRIPTION,
    event: 'counting:counted',
    module: 'fun',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_COUNTING_MILESTONE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'count', label: T.BLOCK_ON_COUNTING_MILESTONE_OUTPUT_COUNT_LABEL, type: 'Number' },
      { id: 'channel', label: T.BLOCK_ON_COUNTING_MILESTONE_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
    config: [
      { key: TRIGGER_THRESHOLD_KEY, label: T.BLOCK_ON_COUNTING_MILESTONE_CONFIG_LABEL, type: 'number', defaultValue: 100, min: 1, max: 10_000_000 },
    ],
  },
  {
    type: 'OnCountingBroken',
    label: T.BLOCK_ON_COUNTING_BROKEN_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_COUNTING_BROKEN_DESCRIPTION,
    event: 'counting:broken',
    module: 'fun',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_COUNTING_BROKEN_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'count', label: T.BLOCK_ON_COUNTING_BROKEN_OUTPUT_COUNT_LABEL, type: 'Number' },
      { id: 'channel', label: T.BLOCK_ON_COUNTING_BROKEN_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
  },
  {
    type: 'OnConfessionPosted',
    label: T.BLOCK_ON_CONFESSION_POSTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_CONFESSION_POSTED_DESCRIPTION,
    event: 'confession:posted',
    module: 'confessions',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'number', label: T.BLOCK_ON_CONFESSION_POSTED_OUTPUT_NUMBER_LABEL, type: 'Number' },
      { id: 'content', label: T.BLOCK_ON_CONFESSION_POSTED_OUTPUT_CONTENT_LABEL, type: 'String' },
      { id: 'channel', label: T.BLOCK_ON_CONFESSION_POSTED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'message', label: T.BLOCK_ON_CONFESSION_POSTED_OUTPUT_MESSAGE_LABEL, type: 'Message' },
    ],
  },
  {
    type: 'OnTempVoiceCreated',
    label: T.BLOCK_ON_TEMP_VOICE_CREATED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_TEMP_VOICE_CREATED_DESCRIPTION,
    event: 'tempvoice:created',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_TEMP_VOICE_CREATED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_ON_TEMP_VOICE_CREATED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
    config: [CHANNEL_FILTER_FIELD],
  },
  {
    type: 'OnDropClaimed',
    label: T.BLOCK_ON_DROP_CLAIMED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_DROP_CLAIMED_DESCRIPTION,
    event: 'drop:claimed',
    module: 'drops',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_DROP_CLAIMED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'reward', label: T.BLOCK_ON_DROP_CLAIMED_OUTPUT_REWARD_LABEL, type: 'String' },
      { id: 'amount', label: T.BLOCK_ON_DROP_CLAIMED_OUTPUT_AMOUNT_LABEL, type: 'Number' },
      { id: 'channel', label: T.BLOCK_ON_DROP_CLAIMED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
  },
  {
    type: 'OnStaffTaskCompleted',
    label: T.BLOCK_ON_STAFF_TASK_COMPLETED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STAFF_TASK_COMPLETED_DESCRIPTION,
    event: 'staff:task-completed',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_STAFF_TASK_COMPLETED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'title', label: T.BLOCK_ON_STAFF_TASK_COMPLETED_OUTPUT_TITLE_LABEL, type: 'String' },
      { id: 'priority', label: T.BLOCK_ON_STAFF_TASK_COMPLETED_OUTPUT_PRIORITY_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnReputationMilestone',
    label: T.BLOCK_ON_REPUTATION_MILESTONE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_REPUTATION_MILESTONE_DESCRIPTION,
    event: 'reputation:given',
    module: 'reputation',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_REPUTATION_MILESTONE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'total', label: T.BLOCK_ON_REPUTATION_MILESTONE_OUTPUT_TOTAL_LABEL, type: 'Number' },
    ],
    config: [
      { key: TRIGGER_THRESHOLD_KEY, label: T.BLOCK_ON_REPUTATION_MILESTONE_CONFIG_LABEL, type: 'number', defaultValue: 50, min: 1, max: 1_000_000 },
    ],
  },
  {
    type: 'OnReactionMilestone',
    label: T.BLOCK_ON_REACTION_MILESTONE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_REACTION_MILESTONE_DESCRIPTION,
    event: 'reaction:add',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_REACTION_MILESTONE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'emoji', label: T.BLOCK_ON_REACTION_MILESTONE_OUTPUT_EMOJI_LABEL, type: 'String' },
      { id: 'count', label: T.BLOCK_ON_REACTION_MILESTONE_OUTPUT_COUNT_LABEL, type: 'Number' },
      { id: 'message', label: T.BLOCK_ON_REACTION_MILESTONE_OUTPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'channel', label: T.BLOCK_ON_REACTION_MILESTONE_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
    config: [
      { key: TRIGGER_THRESHOLD_KEY, label: T.BLOCK_ON_REACTION_MILESTONE_CONFIG_LABEL, type: 'number', defaultValue: 10, min: 1, max: 100_000 },
      CHANNEL_FILTER_FIELD,
    ],
  },
  {
    type: 'OnLotteryTicketsBought',
    label: T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_DESCRIPTION,
    event: 'lottery:tickets-bought',
    module: 'lottery',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'lottery', label: T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_OUTPUT_LOTTERY_LABEL, type: 'String' },
      { id: 'tickets', label: T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_OUTPUT_TICKETS_LABEL, type: 'Number' },
      { id: 'held', label: T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_OUTPUT_HELD_LABEL, type: 'Number' },
      { id: 'total', label: T.BLOCK_ON_LOTTERY_TICKETS_BOUGHT_OUTPUT_TOTAL_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnLotteryWinner',
    label: T.BLOCK_ON_LOTTERY_WINNER_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_LOTTERY_WINNER_DESCRIPTION,
    event: 'lottery:winner',
    module: 'lottery',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_LOTTERY_WINNER_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'lottery', label: T.BLOCK_ON_LOTTERY_WINNER_OUTPUT_LOTTERY_LABEL, type: 'String' },
      { id: 'rank', label: T.BLOCK_ON_LOTTERY_WINNER_OUTPUT_RANK_LABEL, type: 'Number' },
      { id: 'prize', label: T.BLOCK_ON_LOTTERY_WINNER_OUTPUT_PRIZE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnStreamStarted',
    label: T.BLOCK_ON_STREAM_STARTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STREAM_STARTED_DESCRIPTION,
    event: 'twitch:live-started',
    module: 'twitch',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'streamer', label: T.BLOCK_ON_STREAM_STARTED_OUTPUT_STREAMER_LABEL, type: 'String' },
      { id: 'title', label: T.BLOCK_ON_STREAM_STARTED_OUTPUT_TITLE_LABEL, type: 'String' },
      { id: 'game', label: T.BLOCK_ON_STREAM_STARTED_OUTPUT_GAME_LABEL, type: 'String' },
      { id: 'link', label: T.BLOCK_ON_STREAM_STARTED_OUTPUT_LINK_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnStreamEnded',
    label: T.BLOCK_ON_STREAM_ENDED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STREAM_ENDED_DESCRIPTION,
    event: 'twitch:live-ended',
    module: 'twitch',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'streamer', label: T.BLOCK_ON_STREAM_ENDED_OUTPUT_STREAMER_LABEL, type: 'String' },
      { id: 'title', label: T.BLOCK_ON_STREAM_ENDED_OUTPUT_TITLE_LABEL, type: 'String' },
      { id: 'minutes', label: T.BLOCK_ON_STREAM_ENDED_OUTPUT_MINUTES_LABEL, type: 'Number' },
      { id: 'link', label: T.BLOCK_ON_STREAM_ENDED_OUTPUT_LINK_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnShopPurchase',
    label: T.BLOCK_ON_SHOP_PURCHASE_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SHOP_PURCHASE_DESCRIPTION,
    event: 'shop:order-completed',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SHOP_PURCHASE_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'buyer', label: T.BLOCK_ON_SHOP_PURCHASE_OUTPUT_BUYER_LABEL, type: 'Member' },
      { id: 'offer', label: T.BLOCK_ON_SHOP_PURCHASE_OUTPUT_OFFER_LABEL, type: 'String' },
      { id: 'price', label: T.BLOCK_ON_SHOP_PURCHASE_OUTPUT_PRICE_LABEL, type: 'Number' },
      { id: 'isGift', label: T.BLOCK_ON_SHOP_PURCHASE_OUTPUT_IS_GIFT_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnShopOrderRefused',
    label: T.BLOCK_ON_SHOP_ORDER_REFUSED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_SHOP_ORDER_REFUSED_DESCRIPTION,
    event: 'shop:order-refused',
    module: 'economy',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_SHOP_ORDER_REFUSED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_SHOP_ORDER_REFUSED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'offer', label: T.BLOCK_ON_SHOP_ORDER_REFUSED_OUTPUT_OFFER_LABEL, type: 'String' },
      { id: 'price', label: T.BLOCK_ON_SHOP_ORDER_REFUSED_OUTPUT_PRICE_LABEL, type: 'Number' },
      { id: 'reason', label: T.BLOCK_ON_SHOP_ORDER_REFUSED_OUTPUT_REASON_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnBanAppealSubmitted',
    label: T.BLOCK_ON_BAN_APPEAL_SUBMITTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_BAN_APPEAL_SUBMITTED_DESCRIPTION,
    event: 'ban-appeal:submitted',
    module: 'ban_appeals',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_BAN_APPEAL_SUBMITTED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'sanctions', label: T.BLOCK_ON_BAN_APPEAL_SUBMITTED_OUTPUT_SANCTIONS_LABEL, type: 'Number' },
    ],
  },
  {
    /**
     * Les booléens servent aux conditions « l'appel est … » : comparer le libellé
     * à un texte fixe ne se relirait pas.
     */
    type: 'OnBanAppealDecided',
    label: T.BLOCK_ON_BAN_APPEAL_DECIDED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_BAN_APPEAL_DECIDED_DESCRIPTION,
    event: 'ban-appeal:decided',
    module: 'ban_appeals',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'decisionLabel', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_DECISION_LABEL_LABEL, type: 'String' },
      { id: 'reason', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'isAccepted', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_IS_ACCEPTED_LABEL, type: 'Boolean' },
      { id: 'isDenied', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_IS_DENIED_LABEL, type: 'Boolean' },
      { id: 'isPermanent', label: T.BLOCK_ON_BAN_APPEAL_DECIDED_OUTPUT_IS_PERMANENT_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'OnCandidatureAccepted',
    label: T.BLOCK_ON_CANDIDATURE_ACCEPTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_CANDIDATURE_ACCEPTED_DESCRIPTION,
    event: 'recruitment:hired',
    module: 'recruitment',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_CANDIDATURE_ACCEPTED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_CANDIDATURE_ACCEPTED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'grade', label: T.BLOCK_ON_CANDIDATURE_ACCEPTED_OUTPUT_GRADE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnCandidatureRejected',
    label: T.BLOCK_ON_CANDIDATURE_REJECTED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_CANDIDATURE_REJECTED_DESCRIPTION,
    event: 'recruitment:rejected',
    module: 'recruitment',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_CANDIDATURE_REJECTED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'staff', label: T.BLOCK_ON_CANDIDATURE_REJECTED_OUTPUT_STAFF_LABEL, type: 'Member' },
      { id: 'reason', label: T.BLOCK_ON_CANDIDATURE_REJECTED_OUTPUT_REASON_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnStaffAbsenceApproved',
    label: T.BLOCK_ON_STAFF_ABSENCE_APPROVED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STAFF_ABSENCE_APPROVED_DESCRIPTION,
    event: 'absence:approved',
    module: 'absences',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_STAFF_ABSENCE_APPROVED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'absenceType', label: T.BLOCK_ON_STAFF_ABSENCE_APPROVED_OUTPUT_ABSENCE_TYPE_LABEL, type: 'String' },
      { id: 'reason', label: T.BLOCK_ON_STAFF_ABSENCE_APPROVED_OUTPUT_REASON_LABEL, type: 'String' },
      { id: 'startDate', label: T.BLOCK_ON_STAFF_ABSENCE_APPROVED_OUTPUT_START_DATE_LABEL, type: 'String' },
      { id: 'endDate', label: T.BLOCK_ON_STAFF_ABSENCE_APPROVED_OUTPUT_END_DATE_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnStaffAbsenceEnded',
    label: T.BLOCK_ON_STAFF_ABSENCE_ENDED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_STAFF_ABSENCE_ENDED_DESCRIPTION,
    event: 'absence:ended',
    module: 'absences',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_STAFF_ABSENCE_ENDED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'absenceType', label: T.BLOCK_ON_STAFF_ABSENCE_ENDED_OUTPUT_ABSENCE_TYPE_LABEL, type: 'String' },
      { id: 'reason', label: T.BLOCK_ON_STAFF_ABSENCE_ENDED_OUTPUT_REASON_LABEL, type: 'String' },
    ],
  },
  {
    type: 'OnEventRegistered',
    label: T.BLOCK_ON_EVENT_REGISTERED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_EVENT_REGISTERED_DESCRIPTION,
    event: 'event:registered',
    module: 'events',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'member', label: T.BLOCK_ON_EVENT_REGISTERED_OUTPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'event', label: T.BLOCK_ON_EVENT_REGISTERED_OUTPUT_EVENT_LABEL, type: 'String' },
      { id: 'registrations', label: T.BLOCK_ON_EVENT_REGISTERED_OUTPUT_REGISTRATIONS_LABEL, type: 'Number' },
      { id: 'maxEntries', label: T.BLOCK_ON_EVENT_REGISTERED_OUTPUT_MAX_ENTRIES_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'OnEventPublished',
    label: T.BLOCK_ON_EVENT_PUBLISHED_LABEL,
    category: 'trigger',
    description:
      T.BLOCK_ON_EVENT_PUBLISHED_DESCRIPTION,
    event: 'event:published',
    module: 'events',
    inputs: [],
    outputs: [
      EXEC_OUT,
      { id: 'event', label: T.BLOCK_ON_EVENT_PUBLISHED_OUTPUT_EVENT_LABEL, type: 'String' },
      { id: 'channel', label: T.BLOCK_ON_EVENT_PUBLISHED_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
    ],
  },
];

// ============================================================================
// CONTRÔLE DE FLUX
// ============================================================================

const FLOW            = [
  {
    type: 'If',
    label: T.BLOCK_IF_LABEL,
    category: 'flow',
    description: T.BLOCK_IF_DESCRIPTION,
    inputs: [EXEC_IN, { id: 'condition', label: T.BLOCK_IF_INPUT_CONDITION_LABEL, type: 'Boolean' }],
    outputs: [
      { id: 'true', label: T.BLOCK_IF_OUTPUT_TRUE_LABEL, type: 'Exec' },
      { id: 'false', label: T.BLOCK_IF_OUTPUT_FALSE_LABEL, type: 'Exec' },
    ],
  },
  {
    type: 'Switch',
    label: T.BLOCK_SWITCH_LABEL,
    category: 'flow',
    description: T.BLOCK_SWITCH_DESCRIPTION,
    inputs: [EXEC_IN, { id: 'value', label: T.BLOCK_SWITCH_INPUT_VALUE_LABEL, type: 'String' }],
    // Les sorties par cas sont générées à partir de la configuration ;
    // « Sinon » est toujours présent.
    outputs: [{ id: 'default', label: T.BLOCK_SWITCH_OUTPUT_DEFAULT_LABEL, type: 'Exec' }],
    config: [
      { key: 'cases', label: T.BLOCK_SWITCH_CONFIG_CASES_LABEL, type: 'cases', defaultValue: [] },
    ],
  },
  {
    type: 'ForEach',
    label: T.BLOCK_FOR_EACH_LABEL,
    category: 'flow',
    description: T.BLOCK_FOR_EACH_DESCRIPTION,
    inputs: [EXEC_IN, { id: 'list', label: T.BLOCK_FOR_EACH_INPUT_LIST_LABEL, type: 'List' }],
    outputs: [
      { id: 'body', label: T.BLOCK_FOR_EACH_OUTPUT_BODY_LABEL, type: 'Exec' },
      { id: 'done', label: T.BLOCK_FOR_EACH_OUTPUT_DONE_LABEL, type: 'Exec' },
      { id: 'item', label: T.BLOCK_FOR_EACH_OUTPUT_ITEM_LABEL, type: 'String' },
      { id: 'index', label: T.BLOCK_FOR_EACH_OUTPUT_INDEX_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'Delay',
    label: T.BLOCK_DELAY_LABEL,
    category: 'flow',
    description: T.BLOCK_DELAY_DESCRIPTION,
    inputs: [EXEC_IN, { id: 'seconds', label: T.BLOCK_DELAY_INPUT_SECONDS_LABEL, type: 'Number', optional: true }],
    outputs: [EXEC_OUT],
    config: [
      { key: 'seconds', label: T.BLOCK_DELAY_CONFIG_SECONDS_LABEL, type: 'number', defaultValue: 60, min: 1, max: 2_592_000 },
    ],
  },
  {
    type: 'Cooldown',
    label: T.BLOCK_COOLDOWN_LABEL,
    category: 'flow',
    description:
      T.BLOCK_COOLDOWN_DESCRIPTION,
    inputs: [EXEC_IN],
    outputs: [
      { id: 'next', label: T.BLOCK_COOLDOWN_OUTPUT_NEXT_LABEL, type: 'Exec' },
      { id: 'blocked', label: T.BLOCK_COOLDOWN_OUTPUT_BLOCKED_LABEL, type: 'Exec' },
    ],
    config: [
      { key: 'seconds', label: T.BLOCK_COOLDOWN_CONFIG_SECONDS_LABEL, type: 'number', defaultValue: 3600, min: 1, max: MAX_COOLDOWN_SECONDS },
      {
        key: 'scope',
        label: T.BLOCK_COOLDOWN_CONFIG_SCOPE_LABEL,
        type: 'select',
        defaultValue: 'member',
        options: COOLDOWN_SCOPES.map((scope) => ({ value: scope, label: COOLDOWN_SCOPE_LABELS[scope] })),
      },
    ],
  },
];

// ============================================================================
// ACTIONS
// ============================================================================

const ACTIONS            = [
  {
    type: 'SendMessage',
    label: T.BLOCK_SEND_MESSAGE_LABEL,
    category: 'action',
    description:
      T.BLOCK_SEND_MESSAGE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'channel', label: T.BLOCK_SEND_MESSAGE_INPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'text', label: T.BLOCK_SEND_MESSAGE_INPUT_TEXT_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
    config: [BUTTONS_FIELD],
  },
  {
    type: 'SendEmbed',
    label: T.BLOCK_SEND_EMBED_LABEL,
    category: 'action',
    description:
      T.BLOCK_SEND_EMBED_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'channel', label: T.BLOCK_SEND_EMBED_INPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'title', label: T.BLOCK_SEND_EMBED_INPUT_TITLE_LABEL, type: 'String' },
      { id: 'description', label: T.BLOCK_SEND_EMBED_INPUT_DESCRIPTION_LABEL, type: 'String' },
      { id: 'content', label: T.BLOCK_SEND_EMBED_INPUT_CONTENT_LABEL, type: 'String', optional: true },
      ...EMBED_EXTRA_INPUTS,
    ],
    outputs: [EXEC_OUT],
    config: [
      { key: 'color', label: T.BLOCK_SEND_EMBED_CONFIG_COLOR_LABEL, type: 'text', placeholder: '#5865F2', defaultValue: '#5865F2' },
      {
        key: 'infoMenu',
        label: T.BLOCK_SEND_EMBED_CONFIG_INFO_MENU_LABEL,
        type: 'textarea',
        placeholder: T.BLOCK_SEND_EMBED_CONFIG_INFO_MENU_PLACEHOLDER,
        defaultValue: '',
      },
      BUTTONS_FIELD,
    ],
  },
  {
    type: 'SendDM',
    label: T.BLOCK_SEND_DM_LABEL,
    category: 'action',
    description: T.BLOCK_SEND_DM_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_SEND_DM_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'text', label: T.BLOCK_SEND_DM_INPUT_TEXT_LABEL, type: 'String', optional: true },
      { id: 'title', label: T.BLOCK_SEND_DM_INPUT_TITLE_LABEL, type: 'String', optional: true },
      { id: 'description', label: T.BLOCK_SEND_DM_INPUT_DESCRIPTION_LABEL, type: 'String', optional: true },
      ...EMBED_EXTRA_INPUTS,
    ],
    outputs: [EXEC_OUT],
    config: [
      { key: 'color', label: T.BLOCK_SEND_DM_CONFIG_COLOR_LABEL, type: 'text', placeholder: '#5865F2', defaultValue: '#5865F2' },
    ],
  },
  {
    type: 'AddRole',
    label: T.BLOCK_ADD_ROLE_LABEL,
    category: 'action',
    description: T.BLOCK_ADD_ROLE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_ADD_ROLE_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'role', label: T.BLOCK_ADD_ROLE_INPUT_ROLE_LABEL, type: 'Role' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'RemoveRole',
    label: T.BLOCK_REMOVE_ROLE_LABEL,
    category: 'action',
    description: T.BLOCK_REMOVE_ROLE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_REMOVE_ROLE_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'role', label: T.BLOCK_REMOVE_ROLE_INPUT_ROLE_LABEL, type: 'Role' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'SetNickname',
    label: T.BLOCK_SET_NICKNAME_LABEL,
    category: 'action',
    description: T.BLOCK_SET_NICKNAME_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_SET_NICKNAME_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'nickname', label: T.BLOCK_SET_NICKNAME_INPUT_NICKNAME_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'TimeoutMember',
    label: T.BLOCK_TIMEOUT_MEMBER_LABEL,
    category: 'action',
    description: T.BLOCK_TIMEOUT_MEMBER_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_TIMEOUT_MEMBER_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'minutes', label: T.BLOCK_TIMEOUT_MEMBER_INPUT_MINUTES_LABEL, type: 'Number' },
      { id: 'reason', label: T.BLOCK_TIMEOUT_MEMBER_INPUT_REASON_LABEL, type: 'String', optional: true },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'KickMember',
    label: T.BLOCK_KICK_MEMBER_LABEL,
    category: 'action',
    description: T.BLOCK_KICK_MEMBER_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_KICK_MEMBER_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'reason', label: T.BLOCK_KICK_MEMBER_INPUT_REASON_LABEL, type: 'String', optional: true },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'DeleteMessage',
    label: T.BLOCK_DELETE_MESSAGE_LABEL,
    category: 'action',
    description: T.BLOCK_DELETE_MESSAGE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'message', label: T.BLOCK_DELETE_MESSAGE_INPUT_MESSAGE_LABEL, type: 'Message' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'AddReaction',
    label: T.BLOCK_ADD_REACTION_LABEL,
    category: 'action',
    description: T.BLOCK_ADD_REACTION_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'message', label: T.BLOCK_ADD_REACTION_INPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'emoji', label: T.BLOCK_ADD_REACTION_INPUT_EMOJI_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'PinMessage',
    label: T.BLOCK_PIN_MESSAGE_LABEL,
    category: 'action',
    description: T.BLOCK_PIN_MESSAGE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'message', label: T.BLOCK_PIN_MESSAGE_INPUT_MESSAGE_LABEL, type: 'Message' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'LockChannel',
    label: T.BLOCK_LOCK_CHANNEL_LABEL,
    category: 'action',
    description: T.BLOCK_LOCK_CHANNEL_DESCRIPTION,
    inputs: [EXEC_IN, { id: 'channel', label: T.BLOCK_LOCK_CHANNEL_INPUT_CHANNEL_LABEL, type: 'Channel' }],
    outputs: [EXEC_OUT],
  },
  {
    type: 'UnlockChannel',
    label: T.BLOCK_UNLOCK_CHANNEL_LABEL,
    category: 'action',
    description: T.BLOCK_UNLOCK_CHANNEL_DESCRIPTION,
    inputs: [EXEC_IN, { id: 'channel', label: T.BLOCK_UNLOCK_CHANNEL_INPUT_CHANNEL_LABEL, type: 'Channel' }],
    outputs: [EXEC_OUT],
  },
  {
    type: 'SetSlowmode',
    label: T.BLOCK_SET_SLOWMODE_LABEL,
    category: 'action',
    description: T.BLOCK_SET_SLOWMODE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'channel', label: T.BLOCK_SET_SLOWMODE_INPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'seconds', label: T.BLOCK_SET_SLOWMODE_INPUT_SECONDS_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'CreateThread',
    label: T.BLOCK_CREATE_THREAD_LABEL,
    category: 'action',
    description: T.BLOCK_CREATE_THREAD_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'channel', label: T.BLOCK_CREATE_THREAD_INPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'name', label: T.BLOCK_CREATE_THREAD_INPUT_NAME_LABEL, type: 'String' },
      { id: 'message', label: T.BLOCK_CREATE_THREAD_INPUT_MESSAGE_LABEL, type: 'Message', optional: true },
    ],
    outputs: [EXEC_OUT, { id: 'thread', label: T.BLOCK_CREATE_THREAD_OUTPUT_THREAD_LABEL, type: 'Channel' }],
  },
  {
    type: 'BanMember',
    label: T.BLOCK_BAN_MEMBER_LABEL,
    category: 'action',
    description: T.BLOCK_BAN_MEMBER_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_BAN_MEMBER_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'days', label: T.BLOCK_BAN_MEMBER_INPUT_DAYS_LABEL, type: 'Number', optional: true },
      { id: 'reason', label: T.BLOCK_BAN_MEMBER_INPUT_REASON_LABEL, type: 'String', optional: true },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'CreateTicket',
    label: T.BLOCK_CREATE_TICKET_LABEL,
    category: 'action',
    description: T.BLOCK_CREATE_TICKET_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_CREATE_TICKET_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'subject', label: T.BLOCK_CREATE_TICKET_INPUT_SUBJECT_LABEL, type: 'String' },
      { id: 'type', label: T.BLOCK_CREATE_TICKET_INPUT_TYPE_LABEL, type: 'String', optional: true },
      { id: 'name', label: T.BLOCK_CREATE_TICKET_INPUT_NAME_LABEL, type: 'String', optional: true },
    ],
    outputs: [EXEC_OUT, { id: 'channel', label: T.BLOCK_CREATE_TICKET_OUTPUT_CHANNEL_LABEL, type: 'Channel' }],
  },
  {
    type: 'RenameChannel',
    label: T.BLOCK_RENAME_CHANNEL_LABEL,
    category: 'action',
    description: T.BLOCK_RENAME_CHANNEL_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'channel', label: T.BLOCK_RENAME_CHANNEL_INPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'name', label: T.BLOCK_RENAME_CHANNEL_INPUT_NAME_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'ReplyToMessage',
    label: T.BLOCK_REPLY_TO_MESSAGE_LABEL,
    category: 'action',
    description: T.BLOCK_REPLY_TO_MESSAGE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'message', label: T.BLOCK_REPLY_TO_MESSAGE_INPUT_MESSAGE_LABEL, type: 'Message' },
      { id: 'text', label: T.BLOCK_REPLY_TO_MESSAGE_INPUT_TEXT_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'AddTemporaryRole',
    label: T.BLOCK_ADD_TEMPORARY_ROLE_LABEL,
    category: 'action',
    description: T.BLOCK_ADD_TEMPORARY_ROLE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_ADD_TEMPORARY_ROLE_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'role', label: T.BLOCK_ADD_TEMPORARY_ROLE_INPUT_ROLE_LABEL, type: 'Role' },
      { id: 'minutes', label: T.BLOCK_ADD_TEMPORARY_ROLE_INPUT_MINUTES_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'GiveCoins',
    label: T.BLOCK_GIVE_COINS_LABEL,
    category: 'action',
    description: T.BLOCK_GIVE_COINS_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_GIVE_COINS_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'amount', label: T.BLOCK_GIVE_COINS_INPUT_AMOUNT_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT, { id: 'balance', label: T.BLOCK_GIVE_COINS_OUTPUT_BALANCE_LABEL, type: 'Number' }],
  },
  {
    type: 'RemoveCoins',
    label: T.BLOCK_REMOVE_COINS_LABEL,
    category: 'action',
    description: T.BLOCK_REMOVE_COINS_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_REMOVE_COINS_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'amount', label: T.BLOCK_REMOVE_COINS_INPUT_AMOUNT_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT, { id: 'balance', label: T.BLOCK_REMOVE_COINS_OUTPUT_BALANCE_LABEL, type: 'Number' }],
  },
  {
    type: 'GiveXp',
    label: T.BLOCK_GIVE_XP_LABEL,
    category: 'action',
    description: T.BLOCK_GIVE_XP_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_GIVE_XP_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'amount', label: T.BLOCK_GIVE_XP_INPUT_AMOUNT_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'AddMemberNote',
    label: T.BLOCK_ADD_MEMBER_NOTE_LABEL,
    category: 'action',
    description: T.BLOCK_ADD_MEMBER_NOTE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_ADD_MEMBER_NOTE_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'text', label: T.BLOCK_ADD_MEMBER_NOTE_INPUT_TEXT_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'KeepMessage',
    label: T.BLOCK_KEEP_MESSAGE_LABEL,
    category: 'action',
    description:
      T.BLOCK_KEEP_MESSAGE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'channel', label: T.BLOCK_KEEP_MESSAGE_INPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'text', label: T.BLOCK_KEEP_MESSAGE_INPUT_TEXT_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT, { id: 'message', label: T.BLOCK_KEEP_MESSAGE_OUTPUT_MESSAGE_LABEL, type: 'Message' }],
  },
  {
    type: 'SendLogMessage',
    label: T.BLOCK_SEND_LOG_MESSAGE_LABEL,
    category: 'action',
    description: T.BLOCK_SEND_LOG_MESSAGE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'text', label: T.BLOCK_SEND_LOG_MESSAGE_INPUT_TEXT_LABEL, type: 'String' },
    ],
    outputs: [EXEC_OUT],
  },
  {
    type: 'AddToVariable',
    label: T.BLOCK_ADD_TO_VARIABLE_LABEL,
    category: 'action',
    description:
      T.BLOCK_ADD_TO_VARIABLE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_ADD_TO_VARIABLE_INPUT_MEMBER_LABEL, type: 'Member', optional: true },
      { id: 'amount', label: T.BLOCK_ADD_TO_VARIABLE_INPUT_AMOUNT_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT, { id: 'value', label: T.BLOCK_ADD_TO_VARIABLE_OUTPUT_VALUE_LABEL, type: 'Number' }],
    config: [{ key: 'name', label: T.BLOCK_ADD_TO_VARIABLE_CONFIG_NAME_LABEL, type: 'text', defaultValue: '', placeholder: T.BLOCK_ADD_TO_VARIABLE_CONFIG_NAME_PLACEHOLDER }],
  },
  {
    type: 'SetVariable',
    label: T.BLOCK_SET_VARIABLE_LABEL,
    category: 'action',
    description:
      T.BLOCK_SET_VARIABLE_DESCRIPTION,
    inputs: [
      EXEC_IN,
      { id: 'member', label: T.BLOCK_SET_VARIABLE_INPUT_MEMBER_LABEL, type: 'Member', optional: true },
      { id: 'amount', label: T.BLOCK_SET_VARIABLE_INPUT_AMOUNT_LABEL, type: 'Number' },
    ],
    outputs: [EXEC_OUT, { id: 'value', label: T.BLOCK_SET_VARIABLE_OUTPUT_VALUE_LABEL, type: 'Number' }],
    config: [{ key: 'name', label: T.BLOCK_SET_VARIABLE_CONFIG_NAME_LABEL, type: 'text', defaultValue: '', placeholder: T.BLOCK_SET_VARIABLE_CONFIG_NAME_PLACEHOLDER }],
  },
];

// ============================================================================
// DONNÉES - constantes, sélecteurs et accesseurs
// ============================================================================

const DATA            = [
  {
    type: 'ConstText',
    label: T.BLOCK_CONST_TEXT_LABEL,
    category: 'data',
    description: T.BLOCK_CONST_TEXT_DESCRIPTION,
    inputs: [],
    outputs: [{ id: 'value', label: T.BLOCK_CONST_TEXT_OUTPUT_VALUE_LABEL, type: 'String' }],
    config: [{ key: 'value', label: T.BLOCK_CONST_TEXT_CONFIG_VALUE_LABEL, type: 'textarea', defaultValue: '' }],
  },
  {
    type: 'ConstNumber',
    label: T.BLOCK_CONST_NUMBER_LABEL,
    category: 'data',
    description: T.BLOCK_CONST_NUMBER_DESCRIPTION,
    inputs: [],
    outputs: [{ id: 'value', label: T.BLOCK_CONST_NUMBER_OUTPUT_VALUE_LABEL, type: 'Number' }],
    config: [{ key: 'value', label: T.BLOCK_CONST_NUMBER_CONFIG_VALUE_LABEL, type: 'number', defaultValue: 0 }],
  },
  {
    type: 'ConstBoolean',
    label: T.BLOCK_CONST_BOOLEAN_LABEL,
    category: 'data',
    description: T.BLOCK_CONST_BOOLEAN_DESCRIPTION,
    inputs: [],
    outputs: [{ id: 'value', label: T.BLOCK_CONST_BOOLEAN_OUTPUT_VALUE_LABEL, type: 'Boolean' }],
    config: [{ key: 'value', label: T.BLOCK_CONST_BOOLEAN_CONFIG_VALUE_LABEL, type: 'boolean', defaultValue: false }],
  },
  {
    type: 'FormatText',
    label: T.BLOCK_FORMAT_TEXT_LABEL,
    category: 'data',
    description: T.BLOCK_FORMAT_TEXT_DESCRIPTION,
    // Les entrées sont dérivées des emplacements déclarés en configuration :
    // un texte « Bienvenue {slot0} » n'a qu'une entrée, deux jetons en créent
    // deux. Passer par `resolveNodeInputs` est donc obligatoire pour ce nœud.
    inputs: [],
    outputs: [{ id: 'value', label: T.BLOCK_FORMAT_TEXT_OUTPUT_VALUE_LABEL, type: 'String' }],
    config: [
      { key: 'template', label: T.BLOCK_FORMAT_TEXT_CONFIG_TEMPLATE_LABEL, type: 'textarea', defaultValue: '' },
      { key: 'slots', label: T.BLOCK_FORMAT_TEXT_CONFIG_SLOTS_LABEL, type: 'slots', defaultValue: [] },
    ],
  },
  {
    type: 'SelectRole',
    label: T.BLOCK_SELECT_ROLE_LABEL,
    category: 'data',
    description: T.BLOCK_SELECT_ROLE_DESCRIPTION,
    inputs: [],
    outputs: [{ id: 'role', label: T.BLOCK_SELECT_ROLE_OUTPUT_ROLE_LABEL, type: 'Role' }],
    config: [{ key: 'roleId', label: T.BLOCK_SELECT_ROLE_CONFIG_ROLE_ID_LABEL, type: 'role' }],
  },
  {
    type: 'SelectChannel',
    label: T.BLOCK_SELECT_CHANNEL_LABEL,
    category: 'data',
    description: T.BLOCK_SELECT_CHANNEL_DESCRIPTION,
    inputs: [],
    outputs: [{ id: 'channel', label: T.BLOCK_SELECT_CHANNEL_OUTPUT_CHANNEL_LABEL, type: 'Channel' }],
    config: [{ key: 'channelId', label: T.BLOCK_SELECT_CHANNEL_CONFIG_CHANNEL_ID_LABEL, type: 'channel' }],
  },
  {
    type: 'MemberInfo',
    label: T.BLOCK_MEMBER_INFO_LABEL,
    category: 'data',
    description: T.BLOCK_MEMBER_INFO_DESCRIPTION,
    inputs: [{ id: 'member', label: T.BLOCK_MEMBER_INFO_INPUT_MEMBER_LABEL, type: 'Member' }],
    outputs: [
      { id: 'displayName', label: T.BLOCK_MEMBER_INFO_OUTPUT_DISPLAY_NAME_LABEL, type: 'String' },
      { id: 'tag', label: T.BLOCK_MEMBER_INFO_OUTPUT_TAG_LABEL, type: 'String' },
      { id: 'id', label: T.BLOCK_MEMBER_INFO_OUTPUT_ID_LABEL, type: 'String' },
      { id: 'accountAgeDays', label: T.BLOCK_MEMBER_INFO_OUTPUT_ACCOUNT_AGE_DAYS_LABEL, type: 'Number' },
      { id: 'joinedDaysAgo', label: T.BLOCK_MEMBER_INFO_OUTPUT_JOINED_DAYS_AGO_LABEL, type: 'Number' },
      { id: 'isBot', label: T.BLOCK_MEMBER_INFO_OUTPUT_IS_BOT_LABEL, type: 'Boolean' },
      { id: 'hasAvatar', label: T.BLOCK_MEMBER_INFO_OUTPUT_HAS_AVATAR_LABEL, type: 'Boolean' },
      { id: 'riskScore', label: T.BLOCK_MEMBER_INFO_OUTPUT_RISK_SCORE_LABEL, type: 'Number' },
      { id: 'roles', label: T.BLOCK_MEMBER_INFO_OUTPUT_ROLES_LABEL, type: 'List', itemType: 'Role' },
      { id: 'serverTag', label: T.BLOCK_MEMBER_INFO_OUTPUT_SERVER_TAG_LABEL, type: 'String' },
      { id: 'hasServerTag', label: T.BLOCK_MEMBER_INFO_OUTPUT_HAS_SERVER_TAG_LABEL, type: 'Boolean' },
      { id: 'isBooster', label: T.BLOCK_MEMBER_INFO_OUTPUT_IS_BOOSTER_LABEL, type: 'Boolean' },
      { id: 'isAdmin', label: T.BLOCK_MEMBER_INFO_OUTPUT_IS_ADMIN_LABEL, type: 'Boolean' },
      { id: 'roleCount', label: T.BLOCK_MEMBER_INFO_OUTPUT_ROLE_COUNT_LABEL, type: 'Number' },
      { id: 'level', label: T.BLOCK_MEMBER_INFO_OUTPUT_LEVEL_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'MessageInfo',
    label: T.BLOCK_MESSAGE_INFO_LABEL,
    category: 'data',
    description: T.BLOCK_MESSAGE_INFO_DESCRIPTION,
    inputs: [{ id: 'message', label: T.BLOCK_MESSAGE_INFO_INPUT_MESSAGE_LABEL, type: 'Message' }],
    outputs: [
      { id: 'content', label: T.BLOCK_MESSAGE_INFO_OUTPUT_CONTENT_LABEL, type: 'String' },
      { id: 'author', label: T.BLOCK_MESSAGE_INFO_OUTPUT_AUTHOR_LABEL, type: 'Member' },
      { id: 'channel', label: T.BLOCK_MESSAGE_INFO_OUTPUT_CHANNEL_LABEL, type: 'Channel' },
      { id: 'length', label: T.BLOCK_MESSAGE_INFO_OUTPUT_LENGTH_LABEL, type: 'Number' },
      { id: 'hasLink', label: T.BLOCK_MESSAGE_INFO_OUTPUT_HAS_LINK_LABEL, type: 'Boolean' },
      { id: 'hasAttachment', label: T.BLOCK_MESSAGE_INFO_OUTPUT_HAS_ATTACHMENT_LABEL, type: 'Boolean' },
      { id: 'hasMention', label: T.BLOCK_MESSAGE_INFO_OUTPUT_HAS_MENTION_LABEL, type: 'Boolean' },
    ],
  },
  {
    type: 'ChannelInfo',
    label: T.BLOCK_CHANNEL_INFO_LABEL,
    category: 'data',
    description: T.BLOCK_CHANNEL_INFO_DESCRIPTION,
    inputs: [{ id: 'channel', label: T.BLOCK_CHANNEL_INFO_INPUT_CHANNEL_LABEL, type: 'Channel' }],
    outputs: [
      { id: 'name', label: T.BLOCK_CHANNEL_INFO_OUTPUT_NAME_LABEL, type: 'String' },
      { id: 'id', label: T.BLOCK_CHANNEL_INFO_OUTPUT_ID_LABEL, type: 'String' },
      { id: 'categoryName', label: T.BLOCK_CHANNEL_INFO_OUTPUT_CATEGORY_NAME_LABEL, type: 'String' },
    ],
  },
  {
    /**
     * Valeurs calculées au déclenchement et transportées avec l'exécution : une
     * reprise après « Attendre » relit les mêmes, sans recompter.
     */
    type: 'RunInfo',
    label: T.BLOCK_RUN_INFO_LABEL,
    category: 'data',
    description: T.BLOCK_RUN_INFO_DESCRIPTION,
    inputs: [],
    outputs: [
      { id: 'memberToday', label: T.BLOCK_RUN_INFO_OUTPUT_MEMBER_TODAY_LABEL, type: 'Number' },
      { id: 'memberThisHour', label: T.BLOCK_RUN_INFO_OUTPUT_MEMBER_THIS_HOUR_LABEL, type: 'Number' },
    ],
  },
  {
    type: 'GetVariable',
    label: T.BLOCK_GET_VARIABLE_LABEL,
    category: 'data',
    description:
      T.BLOCK_GET_VARIABLE_DESCRIPTION,
    inputs: [{ id: 'member', label: T.BLOCK_GET_VARIABLE_INPUT_MEMBER_LABEL, type: 'Member', optional: true }],
    outputs: [{ id: 'value', label: T.BLOCK_GET_VARIABLE_OUTPUT_VALUE_LABEL, type: 'Number' }],
    config: [{ key: 'name', label: T.BLOCK_GET_VARIABLE_CONFIG_NAME_LABEL, type: 'text', defaultValue: '', placeholder: T.BLOCK_GET_VARIABLE_CONFIG_NAME_PLACEHOLDER }],
  },
  {
    type: 'RankingInfo',
    label: T.BLOCK_RANKING_INFO_LABEL,
    category: 'data',
    description: T.BLOCK_RANKING_INFO_DESCRIPTION,
    inputs: [],
    outputs: [
      { id: 'topMessagesMonth', label: T.BLOCK_RANKING_INFO_OUTPUT_TOP_MESSAGES_MONTH_LABEL, type: 'String' },
      { id: 'topVoiceMonth', label: T.BLOCK_RANKING_INFO_OUTPUT_TOP_VOICE_MONTH_LABEL, type: 'String' },
      { id: 'topThanksMonth', label: T.BLOCK_RANKING_INFO_OUTPUT_TOP_THANKS_MONTH_LABEL, type: 'String' },
      { id: 'topXp', label: T.BLOCK_RANKING_INFO_OUTPUT_TOP_XP_LABEL, type: 'String' },
    ],
  },
  {
    type: 'GuildInfo',
    label: T.BLOCK_GUILD_INFO_LABEL,
    category: 'data',
    description: T.BLOCK_GUILD_INFO_DESCRIPTION,
    inputs: [],
    outputs: [
      { id: 'name', label: T.BLOCK_GUILD_INFO_OUTPUT_NAME_LABEL, type: 'String' },
      { id: 'memberCount', label: T.BLOCK_GUILD_INFO_OUTPUT_MEMBER_COUNT_LABEL, type: 'Number' },
      { id: 'hour', label: T.BLOCK_GUILD_INFO_OUTPUT_HOUR_LABEL, type: 'Number' },
      { id: 'weekday', label: T.BLOCK_GUILD_INFO_OUTPUT_WEEKDAY_LABEL, type: 'String' },
      { id: 'isWeekend', label: T.BLOCK_GUILD_INFO_OUTPUT_IS_WEEKEND_LABEL, type: 'Boolean' },
    ],
  },
];

// ============================================================================
// LOGIQUE - opérateurs et conditions
// ============================================================================

const LOGIC            = [
  {
    type: 'HasRole',
    label: T.BLOCK_HAS_ROLE_LABEL,
    category: 'logic',
    description: T.BLOCK_HAS_ROLE_DESCRIPTION,
    inputs: [
      { id: 'member', label: T.BLOCK_HAS_ROLE_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'role', label: T.BLOCK_HAS_ROLE_INPUT_ROLE_LABEL, type: 'Role' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_HAS_ROLE_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
  },
  {
    type: 'HasAnyRole',
    label: T.BLOCK_HAS_ANY_ROLE_LABEL,
    category: 'logic',
    description: T.BLOCK_HAS_ANY_ROLE_DESCRIPTION,
    inputs: [
      { id: 'member', label: T.BLOCK_HAS_ANY_ROLE_INPUT_MEMBER_LABEL, type: 'Member' },
      { id: 'roles', label: T.BLOCK_HAS_ANY_ROLE_INPUT_ROLES_LABEL, type: 'String' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_HAS_ANY_ROLE_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
  },
  {
    type: 'TextStartsWith',
    label: T.BLOCK_TEXT_STARTS_WITH_LABEL,
    category: 'logic',
    description: T.BLOCK_TEXT_STARTS_WITH_DESCRIPTION,
    inputs: [
      { id: 'text', label: T.BLOCK_TEXT_STARTS_WITH_INPUT_TEXT_LABEL, type: 'String' },
      { id: 'search', label: T.BLOCK_TEXT_STARTS_WITH_INPUT_SEARCH_LABEL, type: 'String' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_TEXT_STARTS_WITH_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
  },
  {
    type: 'ChannelEquals',
    label: T.BLOCK_CHANNEL_EQUALS_LABEL,
    category: 'logic',
    description: T.BLOCK_CHANNEL_EQUALS_DESCRIPTION,
    inputs: [
      { id: 'a', label: T.BLOCK_CHANNEL_EQUALS_INPUT_A_LABEL, type: 'Channel' },
      { id: 'b', label: T.BLOCK_CHANNEL_EQUALS_INPUT_B_LABEL, type: 'Channel' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_CHANNEL_EQUALS_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
  },
  {
    type: 'TextContains',
    label: T.BLOCK_TEXT_CONTAINS_LABEL,
    category: 'logic',
    description: T.BLOCK_TEXT_CONTAINS_DESCRIPTION,
    inputs: [
      { id: 'text', label: T.BLOCK_TEXT_CONTAINS_INPUT_TEXT_LABEL, type: 'String' },
      { id: 'search', label: T.BLOCK_TEXT_CONTAINS_INPUT_SEARCH_LABEL, type: 'String' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_TEXT_CONTAINS_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
    config: [{ key: 'caseSensitive', label: T.BLOCK_TEXT_CONTAINS_CONFIG_CASE_SENSITIVE_LABEL, type: 'boolean', defaultValue: false }],
  },
  {
    type: 'TextEquals',
    label: T.BLOCK_TEXT_EQUALS_LABEL,
    category: 'logic',
    description: T.BLOCK_TEXT_EQUALS_DESCRIPTION,
    inputs: [
      { id: 'a', label: T.BLOCK_TEXT_EQUALS_INPUT_A_LABEL, type: 'String' },
      { id: 'b', label: T.BLOCK_TEXT_EQUALS_INPUT_B_LABEL, type: 'String' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_TEXT_EQUALS_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
    config: [{ key: 'caseSensitive', label: T.BLOCK_TEXT_EQUALS_CONFIG_CASE_SENSITIVE_LABEL, type: 'boolean', defaultValue: false }],
  },
  {
    type: 'Compare',
    label: T.BLOCK_COMPARE_LABEL,
    category: 'logic',
    description: T.BLOCK_COMPARE_DESCRIPTION,
    inputs: [
      { id: 'a', label: 'A', type: 'Number' },
      { id: 'b', label: 'B', type: 'Number' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_COMPARE_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
    config: [{
      key: 'operator',
      label: T.BLOCK_COMPARE_CONFIG_OPERATOR_LABEL,
      type: 'select',
      defaultValue: 'gt',
      options: [
        { value: 'gt', label: 'A > B' },
        { value: 'gte', label: 'A ≥ B' },
        { value: 'lt', label: 'A < B' },
        { value: 'lte', label: 'A ≤ B' },
        { value: 'eq', label: 'A = B' },
        { value: 'neq', label: 'A ≠ B' },
      ],
    }],
  },
  {
    type: 'Logic',
    label: T.BLOCK_LOGIC_LABEL,
    category: 'logic',
    description: T.BLOCK_LOGIC_DESCRIPTION,
    inputs: [
      { id: 'a', label: 'A', type: 'Boolean' },
      { id: 'b', label: 'B', type: 'Boolean' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_LOGIC_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
    config: [{
      key: 'operator',
      label: T.BLOCK_LOGIC_CONFIG_OPERATOR_LABEL,
      type: 'select',
      defaultValue: 'and',
      options: [{ value: 'and', label: T.BLOCK_LOGIC_CONFIG_OPERATOR_OPTION_AND_LABEL }, { value: 'or', label: T.BLOCK_LOGIC_CONFIG_OPERATOR_OPTION_OR_LABEL }],
    }],
  },
  {
    type: 'Not',
    label: T.BLOCK_NOT_LABEL,
    category: 'logic',
    description: T.BLOCK_NOT_DESCRIPTION,
    inputs: [{ id: 'value', label: T.BLOCK_NOT_INPUT_VALUE_LABEL, type: 'Boolean' }],
    outputs: [{ id: 'result', label: T.BLOCK_NOT_OUTPUT_RESULT_LABEL, type: 'Boolean' }],
  },
  {
    type: 'Concat',
    label: T.BLOCK_CONCAT_LABEL,
    category: 'logic',
    description: T.BLOCK_CONCAT_DESCRIPTION,
    inputs: [
      { id: 'a', label: 'A', type: 'String' },
      { id: 'b', label: 'B', type: 'String' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_CONCAT_OUTPUT_RESULT_LABEL, type: 'String' }],
    config: [{ key: 'separator', label: T.BLOCK_CONCAT_CONFIG_SEPARATOR_LABEL, type: 'text', defaultValue: '' }],
  },
  {
    type: 'TextLength',
    label: T.BLOCK_TEXT_LENGTH_LABEL,
    category: 'logic',
    description: T.BLOCK_TEXT_LENGTH_DESCRIPTION,
    inputs: [{ id: 'text', label: T.BLOCK_TEXT_LENGTH_INPUT_TEXT_LABEL, type: 'String' }],
    outputs: [{ id: 'result', label: T.BLOCK_TEXT_LENGTH_OUTPUT_RESULT_LABEL, type: 'Number' }],
  },
  {
    type: 'Math',
    label: T.BLOCK_MATH_LABEL,
    category: 'logic',
    description: T.BLOCK_MATH_DESCRIPTION,
    inputs: [
      { id: 'a', label: 'A', type: 'Number' },
      { id: 'b', label: 'B', type: 'Number' },
    ],
    outputs: [{ id: 'result', label: T.BLOCK_MATH_OUTPUT_RESULT_LABEL, type: 'Number' }],
    config: [{
      key: 'operator',
      label: T.BLOCK_MATH_CONFIG_OPERATOR_LABEL,
      type: 'select',
      defaultValue: 'add',
      options: [
        { value: 'add', label: 'A + B' },
        { value: 'sub', label: 'A − B' },
        { value: 'mul', label: 'A × B' },
        { value: 'div', label: 'A ÷ B' },
      ],
    }],
  },
  {
    type: 'ListLength',
    label: T.BLOCK_LIST_LENGTH_LABEL,
    category: 'logic',
    description: T.BLOCK_LIST_LENGTH_DESCRIPTION,
    inputs: [{ id: 'list', label: T.BLOCK_LIST_LENGTH_INPUT_LIST_LABEL, type: 'List' }],
    outputs: [{ id: 'result', label: T.BLOCK_LIST_LENGTH_OUTPUT_RESULT_LABEL, type: 'Number' }],
  },
];

// ============================================================================
// REGISTRE
// ============================================================================

/**
 * Nombre de jours d'un déclencheur d'ancienneté ou d'inactivité, `null` s'il
 * manque ou sort des bornes.
 */
export function readMemberDays(graph               )                {
  const trigger = graph.nodes.find((node) => isMemberDaysTrigger(node.type));
  if (!trigger) return null;
  const days = Number(trigger.config?.days);
  return Number.isInteger(days) && days >= 1 && days <= MAX_MEMBER_DAYS ? days : null;
}

/**
 * Palier réglé sur le déclencheur d'un graphe, ramené dans ses bornes ; la
 * valeur par défaut quand il n'est pas un nombre. `null` pour un déclencheur
 * sans palier.
 */
export function readTriggerThreshold(graph               )                {
  const trigger = graph.nodes.find((node) => getNodeDef(node.type)?.category === 'trigger');
  const field = trigger ? getNodeDef(trigger.type)?.config?.find((entry) => entry.key === TRIGGER_THRESHOLD_KEY) : undefined;
  if (!trigger || !field) return null;
  const min = field.min ?? 1;
  const max = field.max ?? Number.MAX_SAFE_INTEGER;
  const raw = trigger.config?.[TRIGGER_THRESHOLD_KEY];
  const value = typeof raw === 'number' && Number.isFinite(raw) ? raw : Number(field.defaultValue);
  return Math.min(max, Math.max(min, Math.round(value)));
}

/**
 * Salons retenus par le filtre du déclencheur d'un graphe. Vide quand le
 * déclencheur n'en propose pas : une valeur restée dans la configuration après
 * un changement de déclencheur ne filtre rien.
 */
export function readTriggerChannelFilter(graph               )           {
  const trigger = graph.nodes.find((node) => getNodeDef(node.type)?.category === 'trigger');
  if (!trigger) return [];
  if (!getNodeDef(trigger.type)?.config?.some((field) => field.key === TRIGGER_CHANNEL_FILTER_KEY)) return [];

  const raw = trigger.config?.[TRIGGER_CHANNEL_FILTER_KEY];
  return Array.isArray(raw) ? raw.filter((id)               => typeof id === 'string' && id !== '') : [];
}

/**
 * Rôles retenus par le filtre du déclencheur d'un graphe, avec les mêmes
 * garde-fous que le filtre de salons.
 */
export function readTriggerRoleFilter(graph               )           {
  const trigger = graph.nodes.find((node) => getNodeDef(node.type)?.category === 'trigger');
  if (!trigger) return [];
  if (!getNodeDef(trigger.type)?.config?.some((field) => field.key === TRIGGER_ROLE_FILTER_KEY)) return [];

  const raw = trigger.config?.[TRIGGER_ROLE_FILTER_KEY];
  return Array.isArray(raw) ? raw.filter((id)               => typeof id === 'string' && id !== '') : [];
}

/** Texte d'un filtre du déclencheur, vide quand le déclencheur ne le propose pas. */
function readTriggerTextFilter(graph               , key        )         {
  const trigger = graph.nodes.find((node) => getNodeDef(node.type)?.category === 'trigger');
  if (!trigger) return '';
  if (!getNodeDef(trigger.type)?.config?.some((field) => field.key === key)) return '';

  const raw = trigger.config?.[key];
  return typeof raw === 'string' ? raw : '';
}

const SNOWFLAKE = /\d{17,20}/g;

/**
 * Identifiants de messages d'un filtre saisi à la main. Un lien de message
 * contient aussi le serveur et le salon : seul le dernier identifiant de
 * chaque lien est le message.
 */
export function parseMessageFilter(text        )           {
  const ids = text
    .split(/[\s,;]+/)
    .map((token) => token.match(SNOWFLAKE)?.at(-1))
    .filter((id)               => Boolean(id));
  return [...new Set(ids)];
}

/**
 * Forme comparable d'un émoji. Discord ne transmet que le nom d'un émoji
 * personnalisé, alors que l'admin colle souvent `<:kekw:123>` ou tape
 * `:kekw:`. Le sélecteur de variante (U+FE0F) est retiré des deux côtés :
 * un cœur collé depuis un clavier le porte souvent, celui renvoyé par
 * Discord non, et ils ne se différencient que par lui.
 */
export function normalizeEmoji(raw        )         {
  const trimmed = raw.trim();
  const custom = trimmed.match(/^<a?:(\w+):\d+>$/) ?? trimmed.match(/^:(\w+):$/);
  return (custom ? custom[1] : trimmed).replace(/\uFE0F/g, '');
}

/**
 * Émojis d'un filtre saisi à la main. Des émojis Unicode collés sans espace
 * sont découpés en caractères visibles ; un nom sans deux-points
 * désigne un émoji personnalisé.
 */
export function parseEmojiFilter(text        )           {
  const spaced = text.replace(/<a?:\w+:\d+>/g, (custom) => ` ${custom} `);
  const segmenter = new Intl.Segmenter(undefined, { granularity: 'grapheme' });
  const emojis           = [];

  for (const token of spaced.split(/[\s,;]+/)) {
    if (!token) continue;
    if (/^<a?:\w+:\d+>$/.test(token) || /^:?\w+:?$/.test(token)) {
      emojis.push(normalizeEmoji(token.replace(/^:?(\w+):?$/, ':$1:')));
      continue;
    }
    for (const { segment } of segmenter.segment(token)) emojis.push(normalizeEmoji(segment));
  }

  return [...new Set(emojis.filter(Boolean))];
}

export function readTriggerMessageFilter(graph               )           {
  return parseMessageFilter(readTriggerTextFilter(graph, TRIGGER_MESSAGE_FILTER_KEY));
}

export function readTriggerEmojiFilter(graph               )           {
  return parseEmojiFilter(readTriggerTextFilter(graph, TRIGGER_EMOJI_FILTER_KEY));
}

export function readTriggerButtonFilter(graph               )           {
  return parseButtonKeyFilter(readTriggerTextFilter(graph, TRIGGER_BUTTON_FILTER_KEY));
}

export const NODE_CATALOG            = [...TRIGGERS, ...FLOW, ...ACTIONS, ...DATA, ...LOGIC];

const BY_TYPE = new Map(NODE_CATALOG.map((def) => [def.type, def]));

export function getNodeDef(type        )                      {
  return BY_TYPE.get(type);
}

/**
 * Un nœud n'est disponible que si le module dont il dépend n'est pas retiré du
 * produit. Le test de pause est passé en paramètre : ce paquet ne dépend pas
 * du registre des modules, que le bot comme le dashboard importent déjà.
 */
export function isNodeAvailable(type        , isModulePaused                                      )          {
  return !isModulePaused(getNodeDef(type)?.module);
}

export function isTriggerNode(type        )          {
  return getNodeDef(type)?.category === 'trigger';
}

/** Types d'événements du bus effectivement utilisés par au moins un déclencheur. */
export function triggerEventNames()           {
  return [...new Set(TRIGGERS.map((def) => def.event).filter((e)              => Boolean(e)))];
}

/**
 * Sorties d'exécution d'un nœud, configuration comprise.
 *
 * Le nœud Switch fait exception : ses sorties dépendent des cas saisis par
 * l'utilisateur, elles ne peuvent donc pas être déclarées statiquement.
 */
export function resolveExecOutputs(type        , config                          )            {
  const def = getNodeDef(type);
  if (!def) return [];

  if (type === 'Switch') {
    const cases = Array.isArray(config?.cases) ? (config.cases             ) : [];
    const caseOutputs            = cases
      .filter((value)                  => typeof value === 'string' && value.length > 0)
      .map((value, index) => ({ id: `case-${index}`, label: value, type: 'Exec'          }));
    return [...caseOutputs, { id: 'default', label: T.RESOLVE_EXEC_OUTPUTS_DEFAULT_LABEL, type: 'Exec' }];
  }

  return def.outputs.filter((port) => port.type === 'Exec');
}

/**
 * Ports d'entrée effectifs d'un nœud, une fois sa configuration prise en compte.
 *
 * Seul `FormatText` a des entrées variables : une par emplacement de son texte.
 * L'éditeur, la validation et le moteur doivent passer par ici plutôt que par
 * `def.inputs`, sinon un texte composé apparaîtrait sans aucune entrée.
 */
export function resolveNodeInputs(node              )            {
  const def = getNodeDef(node.type);
  if (!def) return [];

  if (node.type === 'FormatText') {
    const slots = Array.isArray(node.config?.slots) ? (node.config.slots              ) : [];
    return [
      ...def.inputs,
      ...slots
        .filter((slot) => slot && typeof slot.id === 'string')
        .map((slot) => ({ id: slot.id, label: slot.label || slot.id, type: 'String'          })),
    ];
  }

  return def.inputs;
}

/**
 * Type effectif du port « Élément » d'un ForEach, déduit de la liste branchée
 * sur son entrée.
 *
 * Sans cette résolution, itérer sur les rôles d'un membre ne servirait à rien :
 * l'élément sortirait en texte et ne pourrait pas alimenter un « Retirer un
 * rôle ». On remonte donc le fil jusqu'au port source pour lire son `itemType`.
 */
function resolveForEachItemType(node              , graph               )               {
  const listEdge = graph.edges.find((e) => e.target === node.id && e.targetHandle === 'list');
  if (!listEdge) return 'String';

  const sourceNode = graph.nodes.find((n) => n.id === listEdge.source);
  const sourceDef = sourceNode ? getNodeDef(sourceNode.type) : undefined;
  const sourcePort = sourceDef?.outputs.find((p) => p.id === listEdge.sourceHandle);

  return sourcePort?.itemType ?? 'String';
}

/**
 * Ports de sortie effectifs d'un nœud, une fois sa configuration et son
 * câblage pris en compte. C'est cette fonction que doivent utiliser l'éditeur
 * et la validation, jamais `def.outputs` directement.
 */
export function resolveNodeOutputs(node              , graph                )            {
  const def = getNodeDef(node.type);
  if (!def) return [];

  if (node.type === 'Switch') {
    return [
      ...def.outputs.filter((port) => port.type !== 'Exec'),
      ...resolveExecOutputs(node.type, node.config),
    ];
  }

  if (node.type === 'ForEach' && graph) {
    const itemType = resolveForEachItemType(node, graph);
    return def.outputs.map((port) => (port.id === 'item' ? { ...port, type: itemType } : port));
  }

  return def.outputs;
}
