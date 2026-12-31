/**
 * Ce que le bot Rust fait à la place de celui-ci.
 *
 * Les deux bots sont connectés avec le même jeton et reçoivent les mêmes
 * événements. Le code des modules listés ici n'existe plus que dans
 * `rework-rust/src/discord/` : ce bot déclare encore leurs commandes, puis se tait.
 */
import type { Interaction } from 'discord.js';

const RUST_MODULES: ReadonlySet<string> = new Set([
  'analytics', 'auto_responses', 'auto_thread', 'automod', 'birthdays', 'bump_reminder', 'confessions', 'drops',
  'economy', 'giveaways', 'leveling', 'logs', 'lottery', 'raid_protection', 'reaction_roles', 'reputation',
  'sanctions', 'starboard', 'suggestions', 'tickets', 'welcome_goodbye', 'workflows',
]);

/** Commandes portées sans module au registre. */
const RUST_COMMANDS: ReadonlySet<string> = new Set(['ping', 'reminder']);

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

/** Faut-il se taire et laisser l'interaction au bot Rust ? */
export function isLeftToRust(interaction: Interaction, moduleKey: string | undefined): boolean {
  if ('customId' in interaction) {
    const { customId } = interaction;
    const ownerIn = (table: Array<[prefix: string, moduleKey: string]>) => table.find(([prefix]) => customId.startsWith(prefix))?.[1];
    const misplaced = ownerIn(MISPLACED_PREFIXES);
    if (misplaced) return RUST_MODULES.has(misplaced);
    if (customId.startsWith('rappel_snooze:')) return true;
    return RUST_MODULES.has(moduleKey ?? '') || RUST_MODULES.has(ownerIn(UNDECLARED_PREFIXES) ?? '');
  }
  if (moduleKey !== undefined && RUST_MODULES.has(moduleKey)) return true;
  return 'commandName' in interaction && RUST_COMMANDS.has(interaction.commandName);
}
