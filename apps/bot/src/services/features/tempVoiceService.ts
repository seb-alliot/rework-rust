/**
 * Règles de création des salons vocaux temporaires : fonctions pures et
 * vérifiables sans client Discord. La politique par défaut laisse les
 * serveurs déjà configurés inchangés.
 */
import { TEMP_VOICE_VISIBILITES, type TempVoiceOwnerPower, type TempVoiceTextChatMode, type TempVoicePolicy, type TempVoiceVisibilite } from '@kotbo/shared';

export type { TempVoiceOwnerPower, TempVoiceTextChatMode, TempVoicePolicy };

export const TEMP_VOICE_OWNER_POWERS: readonly TempVoiceOwnerPower[] = [
  'mute',
  'deafen',
  'move',
  'manageChannel',
  'manageMessages',
] as const;

export const TEMP_VOICE_TEXT_CHAT_MODES: readonly TempVoiceTextChatMode[] = [
  'inherit',
  'open',
  'inVoice',
  'locked',
  'nobody',
] as const;

export const LEGACY_OWNER_POWERS: readonly TempVoiceOwnerPower[] = ['mute', 'deafen', 'move'] as const;

/** Un salon Discord n'accepte pas plus de 99 places. */
export const MAX_USER_LIMIT = 99;

/** Au-delà, la liste des rôles autorisés d'office n'est plus lisible en page. */
export const MAX_AUTO_ALLOW_ROLES = 10;

export interface StoredTempVoiceGenerator {
  channelId: string;
  categoryId?: string;
  nameTemplate?: string;
  requiredRoleId?: string | null;
  userLimit?: number;
  lockOnCreate?: boolean;
  autoAllowRoleIds?: string[];
  textChat?: TempVoiceTextChatMode;
  ownerPowers?: TempVoiceOwnerPower[];
  /**
   * Les cinq surcharges de présentation, sous les noms que porte la colonne du
   * serveur (`panelMode`, ...) et non sous leurs noms applicatifs : le JSON se
   * relit alors à côté de `temp_voice_mod_permissions_configs` sans table de
   * correspondance dans la tête de qui le lit.
   *
   * Toutes optionnelles, et c'est le fond du modèle : une clé absente hérite,
   * elle ne vaut pas « impose le défaut ». Elles vivent dans le JSON
   * `Guild.tempVoiceGenerators`, donc aucune migration n'est nécessaire pour en
   * ajouter, en retirer ou en changer une.
   */
  panelMode?: ModePanneau;
  stateLayout?: DispositionEtat;
  stateColors?: TeinteEtat;
  panelComponents?: JeuComposants;
  reservationFallbackMode?: RepliReservation;
}

/**
 * Le gabarit par defaut du NOM d'un salon temporaire.
 *
 * Pas de Paraglide ici, et c'est voulu : un nom de salon est ECRIT dans
 * Discord puis range en base (`Guild.tempVoiceNameTemplate`), il n'est pas
 * rendu a chaque affichage. Il ne peut donc pas suivre la langue du serveur,
 * et le defaut reste celui de la base (`guild.prisma`), en francais.
 */
export const DEFAULT_NAME_TEMPLATE = '🔊 Salon de {user}';

export function defaultTempVoicePolicy(): TempVoicePolicy {
  return {
    userLimit: 0,
    lockOnCreate: false,
    autoAllowRoleIds: [],
    textChat: 'inherit',
    ownerPowers: [...LEGACY_OWNER_POWERS],
    visibilite: 'tous',
    reglagesPerso: true,
  };
}

function isSnowflake(value: unknown): value is string {
  return typeof value === 'string' && /^\d{17,20}$/.test(value);
}

/** `everyoneRoleId` est écarté : il passe la validation de format, et l'autoriser d'office
 *  viderait le verrouillage de son sens. */
function normalizeRoleIds(value: unknown, max: number, everyoneRoleId?: string): string[] {
  if (!Array.isArray(value)) return [];
  const ids = value.filter(isSnowflake).filter((id) => id !== everyoneRoleId);
  return [...new Set(ids)].slice(0, max);
}

function normalizeUserLimit(value: unknown): number {
  const parsed = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(parsed)) return 0;
  return Math.min(Math.max(Math.trunc(parsed), 0), MAX_USER_LIMIT);
}

function normalizeOwnerPowers(value: unknown): TempVoiceOwnerPower[] {
  // `undefined` n'est pas « aucun pouvoir », c'est « rien n'a été dit » : le
  // champ absent rend les pouvoirs historiques, la liste vide n'en rend aucun.
  if (!Array.isArray(value)) return [...LEGACY_OWNER_POWERS];
  return TEMP_VOICE_OWNER_POWERS.filter((power) => value.includes(power));
}

function normalizeTextChat(value: unknown): TempVoiceTextChatMode {
  return TEMP_VOICE_TEXT_CHAT_MODES.includes(value as TempVoiceTextChatMode)
    ? (value as TempVoiceTextChatMode)
    : 'inherit';
}

/** Ramène une valeur de la base ou du dashboard à une politique complète :
 *  personne d'autre ne valide ce JSON. */
export function normalizeTempVoicePolicy(raw: unknown, everyoneRoleId?: string): TempVoicePolicy {
  if (!raw || typeof raw !== 'object') return defaultTempVoicePolicy();
  const source = raw as Record<string, unknown>;

  return {
    userLimit: normalizeUserLimit(source.userLimit),
    lockOnCreate: source.lockOnCreate === true,
    autoAllowRoleIds: normalizeRoleIds(source.autoAllowRoleIds, MAX_AUTO_ALLOW_ROLES, everyoneRoleId),
    textChat: normalizeTextChat(source.textChat),
    ownerPowers: normalizeOwnerPowers(source.ownerPowers),
    visibilite: TEMP_VOICE_VISIBILITES.includes(source.visibilite as TempVoiceVisibilite)
      ? (source.visibilite as TempVoiceVisibilite)
      : 'tous',
    reglagesPerso: typeof source.reglagesPerso === 'boolean' ? source.reglagesPerso : true,
  };
}

/** Nombre maximum de générateurs additionnels acceptés pour un serveur. */
export const MAX_ADDITIONAL_GENERATORS = 25;

export function normalizeTempVoiceGeneratorsInput(
  raw: unknown,
  everyoneRoleId?: string,
  mainChannelId?: string | null,
): StoredTempVoiceGenerator[] {
  if (!Array.isArray(raw)) return [];

  const normalized: StoredTempVoiceGenerator[] = [];
  // Le générateur principal occupe déjà son salon : un additionnel dessus ne serait jamais atteint.
  const seen = new Set<string>(mainChannelId ? [mainChannelId] : []);

  for (const value of raw) {
    if (!value || typeof value !== 'object' || Array.isArray(value)) continue;
    const entry = value as Record<string, unknown>;
    if (!isSnowflake(entry.channelId)) continue;
    // Deux générateurs sur le même salon : le second ne serait jamais atteint.
    if (seen.has(entry.channelId)) continue;
    seen.add(entry.channelId);

    const policy = normalizeTempVoicePolicy(entry, everyoneRoleId);
    const nameTemplate = typeof entry.nameTemplate === 'string' && entry.nameTemplate.trim()
      ? entry.nameTemplate.trim().slice(0, 100)
      : DEFAULT_NAME_TEMPLATE;

    normalized.push({
      channelId: entry.channelId,
      ...(isSnowflake(entry.categoryId) ? { categoryId: entry.categoryId } : {}),
      nameTemplate,
      requiredRoleId: isSnowflake(entry.requiredRoleId) ? entry.requiredRoleId : null,
      userLimit: policy.userLimit,
      lockOnCreate: policy.lockOnCreate,
      autoAllowRoleIds: policy.autoAllowRoleIds,
      textChat: policy.textChat,
      ownerPowers: policy.ownerPowers,
      // Sans cette ligne, les surcharges de présentation seraient effacées à
      // CHAQUE enregistrement — cette fonction reconstruit un objet neuf et
      // laisse tomber tout ce qu'elle ne nomme pas. Un administrateur qui touche
      // au gabarit de nom d'un générateur perdrait au passage sa présentation,
      // sans rien voir. Les valeurs hors énumération ne ressortent pas : une
      // clé invalide vaut une clé absente, donc « hérite du serveur ».
      ...ecrireSurchargesPresentation(lireSurchargesPresentation(entry)),
    });

    if (normalized.length >= MAX_ADDITIONAL_GENERATORS) break;
  }

  return normalized;
}

/* ═══════════════════════════════════════════════════════════════════════════
 * Refonte du panneau de gestion (maquette « panneau-vocal-kotbo »).
 *
 * Tout ce qui suit est pur : aucun client Discord, aucune lecture d'horloge,
 * aucun accès base. Le temps est toujours un paramètre — un test qui doit
 * attendre dix minutes n'est pas un test.
 * ═══════════════════════════════════════════════════════════════════════════ */

// ─────────────────────────────────────────────────────────────────────────────
// 7. La présentation du panneau : mode, disposition, teinte, jeu de composants
// ─────────────────────────────────────────────────────────────────────────────

/** Le panneau « classique » (embed + boutons) ou la maquette « FLAT » (une seule
 *  carte compacte). Les deux restent servables : rien ne force une migration. */
export const MODES_PANNEAU = ['CLASSIC', 'FLAT'] as const;
export type ModePanneau = (typeof MODES_PANNEAU)[number];

/** Comment l'état du salon (occupants, réglages actifs) est rangé à l'écran. */
export const DISPOSITIONS_ETAT = ['GRID3', 'GRID2', 'TABLE', 'CARDS'] as const;
export type DispositionEtat = (typeof DISPOSITIONS_ETAT)[number];

/** La teinte du rendu, indépendante du thème Discord de qui regarde. */
export const TEINTES_ETAT = ['NEUTRAL', 'DARK', 'LIGHT'] as const;
export type TeinteEtat = (typeof TEINTES_ETAT)[number];

/** V1 = les composants Discord historiques (embed + rows) ; V2 = les
 *  Components V2 (conteneurs, sections, médias) sortis depuis. */
export const JEUX_COMPOSANTS = ['V1', 'V2'] as const;
export type JeuComposants = (typeof JEUX_COMPOSANTS)[number];

/** Repli quand la personne qui clique « Réserver » ne porte aucun rôle
 *  réservable — voir `planReservation` plus bas, qui en fait usage. */
export const REPLIS_RESERVATION = ['MEMBERS', 'ANY_ROLE', 'FORBIDDEN'] as const;
export type RepliReservation = (typeof REPLIS_RESERVATION)[number];

export interface ReglagesPresentation {
  mode: ModePanneau;
  disposition: DispositionEtat;
  teinte: TeinteEtat;
  composants: JeuComposants;
  repliReservation: RepliReservation;
}

/**
 * Ce qu'un générateur surcharge de la présentation du serveur.
 *
 * Une clé ABSENTE veut dire « hérite du serveur », et ce n'est pas la même chose
 * qu'une clé présente valant le défaut du serveur : c'est précisément pour ça
 * que `normaliserReglagesPresentation` NE SERT PAS ici. Lui comble chaque trou
 * avec le défaut, ce qui transformerait « hérite » en « impose CLASSIC » — un
 * serveur réglé en FLAT verrait tous ses générateurs additionnels le ramener en
 * CLASSIC sans que personne n'ait rien réglé.
 */
export type SurchargesPresentation = Partial<ReglagesPresentation>;

/**
 * Les surcharges réellement posées sur un générateur, bornées à leurs
 * énumérations.
 *
 * Deux écritures possibles, comme pour `normaliserReglagesPresentation` : les
 * noms de colonne (`panelMode`, ...) que le JSON porte, et les noms applicatifs
 * (`mode`, ...), la forme applicative gagnant quand elle est là.
 *
 * Une valeur INCONNUE est traitée comme ABSENTE, pas comme une erreur : le champ
 * hérite alors du serveur. Refuser le générateur entier pour un réglage
 * d'affichage fautif priverait le serveur de ses salons temporaires.
 *
 * ⚠️ Aucune clé n'est jamais posée à `undefined` — seulement omise. C'est ce qui
 * rend l'étalement de `presentationPourGenerateur` sûr : `{ mode: undefined }`
 * écraserait le réglage du serveur au lieu d'en hériter.
 */
export function lireSurchargesPresentation(raw: unknown): SurchargesPresentation {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {};
  const ligne = raw as Record<string, unknown>;
  const surcharges: SurchargesPresentation = {};

  const modeBrut = ligne.mode ?? ligne.panelMode;
  if (MODES_PANNEAU.includes(modeBrut as ModePanneau)) surcharges.mode = modeBrut as ModePanneau;

  const dispositionBrute = ligne.disposition ?? ligne.stateLayout;
  if (DISPOSITIONS_ETAT.includes(dispositionBrute as DispositionEtat)) {
    surcharges.disposition = dispositionBrute as DispositionEtat;
  }

  const teinteBrute = ligne.teinte ?? ligne.stateColors;
  if (TEINTES_ETAT.includes(teinteBrute as TeinteEtat)) surcharges.teinte = teinteBrute as TeinteEtat;

  const composantsBrut = ligne.composants ?? ligne.panelComponents;
  if (JEUX_COMPOSANTS.includes(composantsBrut as JeuComposants)) {
    surcharges.composants = composantsBrut as JeuComposants;
  }

  const repliBrut = ligne.repliReservation ?? ligne.reservationFallbackMode;
  if (REPLIS_RESERVATION.includes(repliBrut as RepliReservation)) {
    surcharges.repliReservation = repliBrut as RepliReservation;
  }

  return surcharges;
}

/** L'inverse de `lireSurchargesPresentation` : la forme rangée dans le JSON
 *  `Guild.tempVoiceGenerators`, sous les noms de colonne. Une surcharge absente
 *  reste absente — elle ne devient pas `null`, qui vaudrait la même chose mais
 *  encombrerait le JSON d'autant de clés que de champs non réglés. */
export function ecrireSurchargesPresentation(
  surcharges: SurchargesPresentation,
): Pick<
  StoredTempVoiceGenerator,
  'panelMode' | 'stateLayout' | 'stateColors' | 'panelComponents' | 'reservationFallbackMode'
> {
  return {
    ...(surcharges.mode ? { panelMode: surcharges.mode } : {}),
    ...(surcharges.disposition ? { stateLayout: surcharges.disposition } : {}),
    ...(surcharges.teinte ? { stateColors: surcharges.teinte } : {}),
    ...(surcharges.composants ? { panelComponents: surcharges.composants } : {}),
    ...(surcharges.repliReservation ? { reservationFallbackMode: surcharges.repliReservation } : {}),
  };
}

/**
 * Vrai UNIQUEMENT pour GRID3 en V1 : c'est la seule disposition que Discord
 * sait rendre nativement, via les champs « inline » de l'embed. Discord n'a
 * aucun composant de colonnes en V2 — GRID2, TABLE, CARDS, et GRID3 lui-même
 * une fois en V2, passent donc tous par une image PNG rendue côté bot.
 */
export function dispositionNative(p: Pick<ReglagesPresentation, 'disposition' | 'composants'>): boolean {
  return p.disposition === 'GRID3' && p.composants === 'V1';
}
