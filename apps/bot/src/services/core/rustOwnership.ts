/**
 * Partage du travail avec le bot Rust, pendant le portage.
 *
 * Les deux bots sont connectés avec le même jeton et reçoivent les mêmes
 * événements. Un ensemble Redis par application, `discord-owner:<application>`,
 * liste ce que le bot Rust a repris : une clé de module (`suggestions`) ou une
 * commande (`/ping`). Tout le reste est traité ici. L'autre moitié est dans
 * `rework-rust/src/discord/shared/owner.rs` : mêmes clés, même réservation.
 *
 * Ensemble vide, ou Redis injoignable : rien n'est au Rust, qui se tait lui
 * aussi dans ces deux cas.
 */
import type { Interaction } from 'discord.js';
import { getRedis } from '../../infra/redis.js';
import { getCurrentInstance } from '../../utils/instanceContext.js';
import { logger } from '../../utils/logger.js';

const REFRESH_MS = 10_000;
/** Plus long que la durée de vie d'une interaction. */
const CLAIM_SECONDS = 900;

/** Copie de l'ensemble, lue sans attente par les écouteurs très fréquents. */
let owned: ReadonlySet<string> = new Set();
let timer: ReturnType<typeof setInterval> | null = null;

/** Ce qu'un module relit quand le Rust le rend : sa mémoire date d'avant. */
const takenBackListeners = new Map<string, () => void>();

/** Un seul écouteur par module : le dernier enregistré remplace le précédent. */
export function onTakenBackFromRust(moduleKey: string, listener: () => void): void {
  takenBackListeners.set(moduleKey, listener);
}

function remember(names: string[]): void {
  const changed = names.length !== owned.size || names.some((name) => !owned.has(name));
  if (!changed) return;
  const before = owned;
  owned = new Set(names);
  logger.info('RustOwnership', `Laissé au bot Rust : ${names.join(', ') || 'rien'}`);
  for (const name of before) if (!owned.has(name)) takenBackListeners.get(name)?.();
}

async function refresh(): Promise<void> {
  const redis = getRedis();
  if (!redis) return remember([]);
  try {
    const application = getCurrentInstance().discordClientId;
    remember(application ? await redis.smembers(`discord-owner:${application}`) : []);
  } catch (err) {
    if (owned.size > 0) logger.warn('RustOwnership', 'Partage avec le bot Rust illisible, tout est repris ici :', err);
    remember([]);
  }
}

/**
 * À attendre avant la connexion à Discord : un module repris par le Rust serait
 * sinon traité par les deux bots à chaque démarrage. Redis est retenté ici, car
 * le bot Rust, lui, retrouve un Redis démarré en retard.
 */
export async function startRustOwnershipSync(): Promise<void> {
  if (timer) return;
  const connectAndRefresh = async () => {
    if (!getRedis()) await (await import('../../infra/redis.js')).initRedis();
    await refresh();
  };
  const run = () => connectAndRefresh()
    .catch((err) => logger.warn('RustOwnership', 'Partage avec le bot Rust non rafraîchi :', err));
  await run();
  timer = setInterval(() => void run(), REFRESH_MS);
  timer.unref?.();
}

/** Lecture de la copie : une bascule met jusqu'à `REFRESH_MS` à être vue. */
export function isOwnedByRust(moduleKey: string | undefined): boolean {
  return moduleKey !== undefined && owned.has(moduleKey);
}

/**
 * `customId` rattachés à un module sans figurer dans ses `interactionPrefixes`.
 * Les ajouter au registre les soumettrait aussi à la garde des modules éteints,
 * ce qui changerait le comportement du bot.
 */
const UNDECLARED_PREFIXES: Array<[prefix: string, moduleKey: string]> = [
  ['suggest_form_', 'suggestions'],
  ['bday:', 'birthdays'],
  ['giveaway_check:', 'giveaways'],
  ['giveaway_list:', 'giveaways'],
  ['rappel_snooze:', '/reminder'],
  ['wpage_select', 'welcome_goodbye'],
  ['tpanel:', 'auto_thread'],
  ['tempvoice:', 'auto_thread'],
  ['hp:', 'automod'],
  ['emojiban:', 'automod'],
  ['aegis:', 'automod'],
  ['shield:', 'raid_protection'],
  ['incident_refuse:', 'raid_protection'],
  ['kpcaptcha:', 'raid_protection'],
  ['logcard:', 'logs'],
  ['case:', 'sanctions'],
  ['casier:', 'sanctions'],
  ['convoc:', 'sanctions'],
  ['modal:convoc:', 'sanctions'],
  ['modal:moderator-note:', 'sanctions'],
  ['modal:signal:', 'sanctions'],
  ['modtools:cache:', 'sanctions'],
  ['modtools:casier:', 'sanctions'],
  ['modtools:sheet:', 'sanctions'],
  ['report_form:', 'sanctions'],
  ['report_modal:', 'sanctions'],
  ['wfbtn:', 'workflows'],
  ['wfinfo:', 'workflows'],
  ['shop:', 'economy'],
];

/**
 * `customId` que le registre donne à un module alors que leur code est dans un
 * autre : ce dernier seul dit à quel bot ils sont. La garde des modules éteints
 * suit toujours le registre.
 */
const MISPLACED_PREFIXES: Array<[prefix: string, moduleKey: string]> = [
  ['vcaptcha:', 'raid_protection'],
];

const verdicts = new WeakMap<Interaction, Promise<boolean>>();

function isInteractionOwned(interaction: Interaction, moduleKey: string | undefined): boolean {
  if ('customId' in interaction) {
    const { customId } = interaction;
    const misplaced = MISPLACED_PREFIXES.find(([prefix]) => customId.startsWith(prefix));
    if (misplaced) return isOwnedByRust(misplaced[1]);
  }
  if (isOwnedByRust(moduleKey)) return true;
  if ('commandName' in interaction) return owned.has(`/${interaction.commandName}`);
  if (!('customId' in interaction)) return false;
  const { customId } = interaction;
  return isOwnedByRust(UNDECLARED_PREFIXES.find(([prefix]) => customId.startsWith(prefix))?.[1]);
}

/**
 * Faut-il se taire et laisser l'interaction au bot Rust ? Ne lève jamais.
 *
 * L'ensemble est relu à chaque fois : avec la seule copie, le premier module
 * repris recevrait deux réponses jusqu'au rafraîchissement, car une copie encore
 * vide ne fait rien réserver. La réservation couvre l'instant de la bascule.
 *
 * Un seul verdict par interaction : les écouteurs qui la reçoivent aussi
 * (`tpanel:`, `tempvoice:`) le partagent, une seconde réservation échouerait.
 */
export function isLeftToRust(interaction: Interaction, moduleKey: string | undefined): Promise<boolean> {
  const known = verdicts.get(interaction);
  if (known) return known;
  const verdict = decide(interaction, moduleKey);
  verdicts.set(interaction, verdict);
  return verdict;
}

async function decide(interaction: Interaction, moduleKey: string | undefined): Promise<boolean> {
  await refresh();
  if (owned.size === 0) return false;
  if (isInteractionOwned(interaction, moduleKey)) return true;
  try {
    const claimed = await getRedis()?.set(`interaction:${interaction.id}`, 'typescript', 'EX', CLAIM_SECONDS, 'NX');
    return claimed === null;
  } catch (err) {
    logger.warn('RustOwnership', `Interaction ${interaction.id} impossible à réserver :`, err);
    return false;
  }
}

/**
 * Module de chaque tâche planifiée qui n'en sert qu'un. Une tâche absente d'ici
 * mêle plusieurs modules, ou n'en a aucun : elle reste toujours à ce bot.
 */
const JOB_MODULES: Record<string, string> = {
  // Commande sans module au registre
  'staff-reminders': '/reminder',

  // Modération et sécurité
  sanctions: 'sanctions',
  convocations: 'sanctions',
  'missing-reports-check': 'sanctions',
  'warn-auto-archive': 'sanctions',
  'aegis-prune': 'automod',
  'message-logs-prune': 'logs',
  'audit-events-prune': 'logs',
  'dc-scan': 'double_accounts',
  'raid-protection-tick': 'raid_protection',
  'raid-protection-locks-renew': 'raid_protection',
  'member-role-snapshots-prune': 'raid_protection',
  'ban-hygiene-scan': 'ban_appeals',

  // Staff
  'staff-warnings-expiration': 'discipline',
  'staff-blacklist-expiration': 'discipline',
  'staff-list-panels': 'staff_directory',
  'widget-refresh': 'staff_directory',
  'meeting-notifications': 'meetings',
  'tutoring-report-reminders': 'tutoring',
  'wellbeing-cases-prune': 'wellbeing',
  'wellbeing-reminders': 'wellbeing',

  // Communauté
  birthdays: 'birthdays',
  'ticket-inactivity': 'tickets',
  'satisfaction-prompt-expiry': 'tickets',
  'giveaways-expiration': 'giveaways',
  'drop-cycle': 'drops',
  'lottery-cycle': 'lottery',
  'tournament-events-extend': 'tournaments',
  'tournament-votes-cycle': 'tournaments',
  'scheduled-events': 'events',
  'seasonal-events-cycle': 'events',
  'custom-event-reminders': 'events',
  'daily-questions': 'events',
  'xp-boosts': 'leveling',
  'season-check': 'seasons',
  'ranked-decay': 'prestige',
  'ranked-events': 'prestige',
  'ranked-streak-freezes': 'prestige',
  'ranked-logs-prune': 'prestige',
  'clan-season-check': 'clans',
  'clan-weekly-digest': 'clans',
  'clan-bet-expiration': 'clans',
  'black-market-cycle': 'economy',
  'raid-cycle': 'economy',
  'tower-idle-expiration': 'economy',
  'tower-daily-podium': 'economy',
  'clan-tower-cycle': 'economy',
  'shop-renewals': 'economy',
  'marketplace-expiration': 'marketplace',

  // Contenu et intégrations
  'welcome-thread-cleanup': 'welcome_goodbye',
  'sticky-expiry': 'auto_thread',
  'form-closure-cycle': 'custom_forms',
  'campaign-cycle': 'campaigns',
  'bump-reminders': 'bump_reminder',
  youtube: 'youtube',
  twitch: 'twitch',
  github: 'social_networks',
  huggingface: 'social_networks',
  'site-scheduled-publish': 'site',
  'site-vote-reminders': 'site',
  'site-weekly-summary': 'site',
  'site-analytics-prune': 'site',
  'workflow-resume': 'workflows',
  'workflow-schedule': 'workflows',
  'workflow-member-days': 'workflows',
  'workflow-temporary-roles': 'workflows',
  'workflow-executions-prune': 'workflows',
  'activity-10min-snapshot': 'analytics',
  'analytics-alerts': 'analytics',
  'analytics-reports': 'analytics',
  'pulse-snapshot': 'analytics',
  'word-stats-prune': 'analytics',
  'stats-retention-prune': 'analytics',
  'channel-health-analysis': 'channel_health',
};

/** À demander juste avant d'exécuter la tâche, pas quand elle est mise en file. */
export async function isJobLeftToRust(jobName: string): Promise<boolean> {
  const moduleKey = JOB_MODULES[jobName];
  if (!moduleKey) return false;
  await refresh();
  return isOwnedByRust(moduleKey);
}
