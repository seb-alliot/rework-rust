import { type Guild, type VoiceBasedChannel, PermissionFlagsBits } from 'discord.js';
import { readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import crypto from 'node:crypto';
import { logger } from '../../utils/logger.js';
import type { RaidProtectionConfig } from '@prisma/client';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';

const guildUiLocale = (guild: Guild) => resolveGuildLocale(guild.id, guild.preferredLocale);

export const VOICE_CODE_LENGTH = 5;

export const VOICE_LOCALES = ['FR', 'EN'] as const;
export type VoiceLocale = (typeof VOICE_LOCALES)[number];
const DEFAULT_VOICE_LOCALE: VoiceLocale = 'FR';

/**
 * Symboles utilisables, par langue : les 26 lettres et les 10 chiffres, dans
 * les deux.
 *
 * 0 et 1 sont écartés du captcha image parce qu'ils s'y confondent avec O et I.
 * À l'oreille rien ne les confond, « zéro » et « O » n'ayant aucun son commun :
 * les exclure ici ne retirait donc que de l'entropie.
 *
 * Les packs sur disque couvrent les 36 symboles : ces listes peuvent en être
 * des sous-ensembles, loadPack ignorant les clips dont le symbole n'y figure
 * pas. Réduire ici ne demande donc aucun redécoupage.
 */
const VOICE_ALPHABETS: Record<VoiceLocale, string> = {
  FR: 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789',
  EN: 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789',
};

export function alphabetFor(locale: VoiceLocale): string {
  return VOICE_ALPHABETS[locale];
}

const PACK_ROOT = fileURLToPath(new URL('../../../assets/captcha-voice/', import.meta.url));

/**
 * Une langue absente ou invalide en base ne doit pas priver le serveur du mode
 * vocal : on retombe sur le français plutôt que de chercher un pack inexistant.
 */
export function normalizeVoiceLocale(value: string | null | undefined): VoiceLocale {
  const upper = value?.toUpperCase();
  return VOICE_LOCALES.includes(upper as VoiceLocale) ? (upper as VoiceLocale) : DEFAULT_VOICE_LOCALE;
}

export function generateVoiceCode(locale: VoiceLocale = DEFAULT_VOICE_LOCALE): string {
  const alphabet = alphabetFor(locale);
  let code = '';
  for (let i = 0; i < VOICE_CODE_LENGTH; i++) {
    code += alphabet[crypto.randomInt(alphabet.length)];
  }
  return code;
}

// ── Pack audio ────────────────────────────────────────────────────────────────

const packCache = new Map<VoiceLocale, Map<string, string[]>>();

/**
 * Variantes retenues. Les prises humaines occupent `-3` dans les deux langues ;
 * `-1` et `-2` etaient la synthese edge-tts, ou « bee », « see », « dee »,
 * « gee », « pee », « tee » et « vee » sont quasi indiscernables en anglais et
 * ou le N francais passait mal.
 *
 * Une liste explicite plutot que la suppression seule des fichiers : `clipFor`
 * tire au hasard, et un seul clip indesirable remis dans le dossier suffirait a
 * rendre un code sur trois inintelligible sans que rien ne le signale. Ajouter
 * une voix demande donc desormais de l'inscrire ici.
 */
const ACCEPTED_VARIANTS = new Set(['3']);

/** Scanne le dossier d'une langue une fois : symbole -> variantes disponibles. */
function loadPack(locale: VoiceLocale): Map<string, string[]> {
  const cached = packCache.get(locale);
  if (cached) return cached;

  const dir = path.join(PACK_ROOT, locale.toLowerCase());
  const pack = new Map<string, string[]>();
  try {
    for (const file of readdirSync(dir)) {
      if (!file.endsWith('.ogg')) continue;
      const [symbol, variant] = file.slice(0, -'.ogg'.length).split('-');
      if (!symbol || !variant || !ACCEPTED_VARIANTS.has(variant)) continue;
      if (!alphabetFor(locale).includes(symbol.toUpperCase())) continue;
      const variants = pack.get(symbol.toUpperCase()) ?? [];
      variants.push(path.join(dir, file));
      pack.set(symbol.toUpperCase(), variants);
    }
  } catch (err) {
    logger.warn('VoiceCaptcha', `Pack audio illisible dans ${dir}`, err);
  }

  packCache.set(locale, pack);
  return pack;
}

/**
 * Le mode vocal n'est utilisable que si chaque symbole de l'alphabet dispose
 * d'au moins un clip dans la langue demandée : un pack incomplet produirait des
 * codes inénonçables.
 */
export function isVoicePackAvailable(locale: VoiceLocale = DEFAULT_VOICE_LOCALE): boolean {
  const pack = loadPack(locale);
  return [...alphabetFor(locale)].every((symbol) => (pack.get(symbol)?.length ?? 0) > 0);
}

// ── Contrôles de configuration ────────────────────────────────────────────────

export type VoiceReadiness =
  | { ok: true; channel: VoiceBasedChannel }
  | { ok: false; reason: string };

/**
 * Vérifie que le mode vocal est réellement praticable sur ce serveur. Tout
 * échec doit renvoyer vers le captcha image plutôt que bloquer le membre.
 *
 * Le contrôle porte autant sur le bot que sur le rôle non-vérifié : une
 * configuration où l'arrivant ne peut pas voir le salon vocal échouerait
 * silencieusement côté membre, sans que rien n'alerte l'administrateur.
 */
export async function checkVoiceReadiness(guild: Guild, config: RaidProtectionConfig): Promise<VoiceReadiness> {
  const uiLocale = await guildUiLocale(guild);
  if (!config.captchaVoiceChannelId) return { ok: false, reason: m.x9_vcaptcha_no_voice_channel({}, { locale: uiLocale }) };

  const locale = normalizeVoiceLocale(config.captchaVoiceLocale);
  if (!isVoicePackAvailable(locale)) {
    return { ok: false, reason: m.x9_vcaptcha_pack_missing({ locale }, { locale: uiLocale }) };
  }

  const channel = await guild.channels.fetch(config.captchaVoiceChannelId).catch(() => null);
  if (!channel?.isVoiceBased()) return { ok: false, reason: m.x9_vcaptcha_channel_not_found({}, { locale: uiLocale }) };

  const me = guild.members.me;
  if (!me) return { ok: false, reason: m.x9_vcaptcha_bot_unavailable({}, { locale: uiLocale }) };

  const botPermissions = channel.permissionsFor(me);
  const required: Array<[bigint, string]> = [
    [PermissionFlagsBits.ViewChannel, m.x9_vcaptcha_perm_view({}, { locale: uiLocale })],
    [PermissionFlagsBits.Connect, m.x9_vcaptcha_perm_connect({}, { locale: uiLocale })],
    [PermissionFlagsBits.Speak, m.x9_vcaptcha_perm_speak({}, { locale: uiLocale })],
    // Sert à éjecter le membre du salon dès son code énoncé, et à en sortir
    // quiconque s'y glisserait hors de son tour.
    [PermissionFlagsBits.MoveMembers, m.x9_vcaptcha_perm_move({}, { locale: uiLocale })],
    // Nécessaire pour poser puis retirer l'autorisation individuelle qui ouvre
    // le salon au seul membre dont c'est le tour.
    [PermissionFlagsBits.ManageRoles, m.x9_vcaptcha_perm_manage_roles({}, { locale: uiLocale })],
  ];
  const missingBot = required.filter(([flag]) => !botPermissions?.has(flag)).map(([, label]) => label);
  if (missingBot.length) {
    return { ok: false, reason: m.x9_vcaptcha_bot_perms_missing({ list: missingBot.join(', ') }, { locale: uiLocale }) };
  }

  const roleCheck = checkUnverifiedRoleAccess(channel, config, uiLocale);
  if (!roleCheck.ok) return roleCheck;

  return { ok: true, channel };
}

/**
 * Le rôle non-vérifié doit voir le salon vocal sans pouvoir y entrer : c'est
 * l'autorisation individuelle posée à son tour qui lui ouvre la porte. Un rôle
 * qui aurait déjà « Se connecter » ferait s'entasser tout le monde dans le
 * salon, et chacun entendrait le code des autres.
 */
export function checkUnverifiedRoleAccess(
  channel: VoiceBasedChannel,
  config: RaidProtectionConfig,
  uiLocale: BotLocale = 'fr'
): { ok: true } | { ok: false; reason: string } {
  if (!config.captchaUnverifiedRoleId) return { ok: false, reason: m.x9_vcaptcha_no_role({}, { locale: uiLocale }) };

  const role = channel.guild.roles.cache.get(config.captchaUnverifiedRoleId);
  if (!role) return { ok: false, reason: m.x9_vcaptcha_role_not_found({}, { locale: uiLocale }) };

  const rolePermissions = channel.permissionsFor(role);
  if (!rolePermissions?.has(PermissionFlagsBits.ViewChannel)) {
    return {
      ok: false,
      reason: m.x9_vcaptcha_role_cannot_see({ role: role.name }, { locale: uiLocale }),
    };
  }

  if (rolePermissions.has(PermissionFlagsBits.Connect)) {
    return {
      ok: false,
      reason: m.x9_vcaptcha_role_can_join({ role: role.name }, { locale: uiLocale }),
    };
  }

  return { ok: true };
}
