/**
 * Moteur d'une ascension de la Tour : une machine à états pure.
 *
 * Chaque clic est une action appliquée à l'état stocké avec la partie, qui renvoie l'état
 * suivant. Aucun accès base, aucun collecteur : la partie survit à un redémarrage du bot,
 * et le service n'a qu'à écrire le résultat sous condition de version.
 */

import {
  type TowerBossMechanic,
  type TowerEventId,
  type TowerHeat,
  type TowerTrait,
} from './rpgTowerContent.js';
import {
  type TowerCoreStats,
  type TowerDoor,
  type TowerEncounterKind,
  type TowerGear,
  type TowerGearSet,
  type TowerMerchantSettings,
  type TowerOffer,
  type TowerSkill,
} from './rpgTowerPolicy.js';
import {
  type TowerCaptiveKind,
  type TowerDirection,
  type TowerExitType,
  type TowerFloorModifier,
  type TowerFloorsAfter,
  type TowerLayout,
  type TowerRoomType,
} from './rpgTowerMap.js';

export type TowerPhase = 'DOORS' | 'COMBAT' | 'LOOT' | 'BLESSING' | 'MERCHANT' | 'EVENT' | 'MERCENARY' | 'MENTOR' | 'ENTRY' | 'TOLL' | 'FOUNTAIN' | 'ORACLE';

export type TowerLogEntry =
  | { k: 'attack'; dmg: number; crit: boolean }
  | { k: 'skill'; name: string; emoji: string; dmg: number; crit: boolean }
  | { k: 'support'; name: string; emoji: string }
  | { k: 'defend'; hp?: number }
  | { k: 'potion'; hp: number }
  | { k: 'heal'; hp: number }
  /** `heavy` : coup puissant annoncé au tour précédent ; `parried` : reçu en garde. */
  | { k: 'monster'; dmg: number; crit: boolean; heavy?: boolean; parried?: boolean }
  | { k: 'evaded' }
  | { k: 'dodged' }
  | { k: 'charge' }
  | { k: 'enrage' }
  | { k: 'thorns'; dmg: number }
  /** Le monstre (trait Rapide) esquive le coup du joueur. */
  | { k: 'foeDodged' }
  | { k: 'shield'; dmg: number }
  | { k: 'shieldBroken' }
  | { k: 'summon'; count: number }
  | { k: 'dispel' }
  | { k: 'phase' }
  | { k: 'regen'; hp: number }
  | { k: 'drain'; hp: number }
  | { k: 'spikes'; dmg: number }
  | { k: 'lastStand' }
  /** Coup du mercenaire. */
  | { k: 'ally'; dmg: number };

export type TowerEncounter = {
  kind: TowerEncounterKind;
  name: string;
  emoji: string;
  health: number;
  maxHealth: number;
  attack: number;
  defense: number;
  speed: number;
  /** Tours restants avant que chaque compétence redevienne disponible. */
  cooldowns: Record<string, number>;
  defenseMultiplier: number;
  evade: boolean;
  log: TowerLogEntry[];
  /** Coups portés par le monstre. Les champs suivants manquent aux parties d'avant leur ajout. */
  turn?: number;
  /** Le prochain coup du monstre est un coup puissant. */
  charging?: boolean;
  enraged?: boolean;
  /** Le joueur s'est défendu : sa prochaine attaque est renforcée. */
  riposte?: boolean;
  traits?: TowerTrait[];
  mechanic?: TowerBossMechanic | null;
  /** Bouclier restant (mécanique SHIELD) : il encaisse avant les PV. */
  shield?: number;
  /** Sbires invoqués (mécanique SUMMONER). */
  minions?: number;
  /** Seconde phase déclenchée (mécanique PHASES). */
  phased?: boolean;
  /** Le joueur a déjà frappé dans ce combat (relique FIRST_STRIKE). */
  opened?: boolean;
  /** Le sursis de la relique LAST_STAND a servi dans ce combat. */
  lastStandUsed?: boolean;
  /** Un coffre qui était une mimique. */
  mimic?: boolean;
  /** Le vaincre ouvre la sortie : gardien d'un péage forcé. */
  opensExit?: boolean;
  /** Monstre errant (sa case de départ) : vaincu, il quitte l'étage. */
  wanderer?: string;
  /** Embuscade : pris au piège, le joueur ne peut pas fuir. */
  ambush?: boolean;
  /** Geôlier d'un prisonnier : le vaincre libère le captif. */
  captive?: TowerCaptiveKind;
  /** Puissance réglée sur la salle (1 : normale). */
  power?: number;
  /** Multiplicateur de l'or et de la chance de butin, quand la salle le fait suivre sa puissance. */
  bounty?: number;
};

/** Étage atteint en montant : son numéro et le nom de sa carte. */
export type TowerClimb = { floor: number; name: string };

/** Ce qui s'est passé à la dernière action, affiché en tête de l'écran suivant. */
export type TowerNotice =
  /** `climbed` : étage atteint quand le gardien d'une carte vient de tomber. */
  | {
    k: 'victory';
    name: string;
    emoji: string;
    gold: number;
    healed: number;
    climbed: TowerClimb | null;
    /** Clé de l'escalier scellé trouvée sur ce monstre, ou sceau allumé en le battant. */
    lock?: TowerLockProgress | null;
    /** Joueur tombé dans cette salle, dont l'équipement vient d'être retrouvé. */
    ghost?: string | null;
    /** Captif libéré en battant son geôlier, et ce qu'il a rendu. */
    captive?: TowerCaptiveGift | null;
  }
  | { k: 'treasure'; gold: number; lock?: TowerLockProgress | null }
  /** Vague suivante d'une épreuve. */
  | { k: 'wave'; wave: number; waves: number; gold: number }
  /** Sortie franchie sans combat : escalier ouvert ou portail. */
  | { k: 'exit'; exit: TowerExitType; climbed: TowerClimb | null; conquered?: boolean }
  /** Piège déclenché, ou évité grâce à la vitesse. */
  | { k: 'trap'; dmg: number; dodged: boolean }
  | { k: 'hired'; gold: number }
  | { k: 'learned'; name: string; emoji: string; gold: number }
  | { k: 'ambush'; dmg: number }
  /** Un monstre errant attaque ; `before` : ce que venait de rapporter la salle, gardé à l'écran. */
  | { k: 'wanderer'; before?: TowerNotice | null }
  | { k: 'oracle'; gold: number; revealed: boolean }
  | { k: 'collapsed' }
  | { k: 'toll_paid'; gold: number; climbed: TowerClimb | null }
  | { k: 'fountain_drink'; hp: number; cost: number }
  | { k: 'fountain_donate'; gold: number }
  | { k: 'mentor_empty' }
  | { k: 'campfire'; hp: number }
  | { k: 'potion'; hp: number }
  | { k: 'equipped'; name: string; emoji: string }
  | { k: 'scrapped'; gold: number }
  | { k: 'blessed'; id: string; rank: number }
  | { k: 'bought'; kind: TowerOffer['kind'] }
  | { k: 'fled'; gold: number }
  | { k: 'rerolled' }
  /** Issue d'un événement : `amount` selon l'événement (PV, or, prix), `won` pour le pari. */
  | { k: 'event'; id: TowerEventId; option: number; amount: number; won?: boolean; item?: string };

/** Progression vers l'ouverture de la sortie, après une clé trouvée ou un sceau allumé. */
export type TowerLockProgress = { kind: 'key' | 'seal'; done: number; needed: number };

/** Ce qu'on sait d'une porte ou d'une salle avant d'y entrer. */
export type TowerRoomInfo = { traits: TowerTrait[]; mechanic: TowerBossMechanic | null; event: TowerEventId | null };

/**
 * Position sur l'étage en cours. Sa carte est copiée en y arrivant : la modifier ensuite ne
 * touche pas à l'étage où se trouve le joueur, seulement aux étages qu'il n'a pas atteints.
 */
export type TowerMapState = {
  layout: TowerLayout;
  /** Ancien compteur de sections, conservé dans les parties d'avant les étages. */
  section?: number;
  /**
   * Salles résolues depuis l'entrée, plus un : c'est ce qui règle la force des monstres, l'or
   * et le butin, pour que la difficulté monte à chaque salle et pas seulement à chaque étage.
   * Absent des parties d'avant les étages, où le numéro d'étage en tenait lieu.
   */
  depth?: number;
  /**
   * Niveau de difficulté à l'arrivée sur l'étage, et profondeur à ce moment-là. La difficulté
   * ne monte que de `TOWER_FLOOR_DEPTH_MAX` salles par étage : sans ce plafond, explorer une
   * grande carte en entier rendait les étages suivants injouables. Absents des parties d'avant
   * ce plafond, qui gardent la profondeur seule.
   */
  floorBase?: number;
  floorStart?: number;
  /** Salle où se trouve le joueur. */
  pos: string;
  /** Salles déjà résolues sur l'étage en cours ; les retraverser ne coûte rien. */
  cleared: string[];
  /** Salle d'où l'on vient, où ramène une fuite. */
  prev?: string;
  /** Traits, mécaniques et événements des salles, tirés en arrivant sur l'étage. */
  rooms?: Record<string, TowerRoomInfo>;
  /**
   * Fantômes de l'étage : l'équipement laissé par un joueur tombé dans une salle de cette même
   * carte. Chargés par le service à l'arrivée sur l'étage ; le moteur ne fait que les remettre.
   */
  ghosts?: TowerGhost[];
  /** Pas faits sur l'étage : un escalier qui s'effondre les compte. */
  steps?: number;
  /** Entrées entre lesquelles le joueur choisit en arrivant ; vidé une fois le choix fait. */
  entryChoices?: string[];
  /** Monstres errants encore en vie sur l'étage. */
  wanderers?: TowerWanderer[];
  /** Un oracle a révélé l'étage sous le brouillard. */
  revealed?: boolean;
  /** Chemin vers la sortie montré par un oracle, sur un étage sans brouillard. */
  oraclePath?: string[];
  /**
   * Tour de clan : salles déjà conquises par le clan du joueur sur cet étage. Elles restent
   * vaincues, et une sortie conquise se franchit sans rien affronter. Posées par le service.
   */
  conquered?: string[];
  /**
   * Étage en feu : salles qui brûlent. Le feu part d'une salle et gagne une voisine à chaque
   * pas. Absent des étages arrivés avant la propagation : chaque nouvelle salle y brûle.
   */
  fire?: string[];
  /** La brume de l'étage s'est levée. */
  mistLifted?: boolean;
};

export type TowerGhost = { roomId: string; userId: string; runId: string; gear: TowerGear };

/** Monstre errant encore en vie : sa case de départ (ses réglages) et sa position. */
export type TowerWanderer = { spawn: string; pos: string; radius: number };

export type TowerCaptiveGift = { kind: 'GOLD' | 'POTION' | 'ALLY'; amount: number };

/** Salle voisine proposée au joueur. */
export type TowerMove = { roomId: string; type: TowerRoomType; direction: TowerDirection; cleared: boolean };

export type TowerState = {
  v: 1;
  rng: number;
  base: TowerCoreStats;
  hp: number;
  gold: number;
  potions: number;
  gear: TowerGearSet;
  blessings: Record<string, number>;
  skills: TowerSkill[];
  phase: TowerPhase;
  doors: TowerDoor[];
  encounter: TowerEncounter | null;
  pendingLoot: TowerGear | null;
  blessingDue: boolean;
  blessingChoices: string[];
  merchant: TowerOffer[];
  shards: number;
  floorsCleared: number;
  kills: number;
  /** Gardiens parmi `kills`. Absent des parties d'avant ce champ. */
  bossKills?: number;
  /**
   * Porte-bonheur acheté avec des éclats : part d'or et de chance d'objet en plus, en combat
   * et dans les coffres. Absent des parties d'avant ce champ, et des ascensions sans amélioration.
   */
  fortune?: number;
  /**
   * Empreinte de la carte de chaque étage atteint, dans l'ordre (voir `towerLayoutKey`) : les
   * statistiques par carte du dashboard. Absent des parties d'avant ce champ, qui ne comptent pas.
   */
  floorKeys?: string[];
  notice: TowerNotice | null;
  /** Carte dessinée, `null` en mode aléatoire. */
  map: TowerMapState | null;
  moves: TowerMove[];
  /**
   * Règles figées à l'entrée : un réglage changé au dashboard ne touche pas aux parties en
   * cours. Absent des parties lancées avant ce champ, qui suivent les réglages du moment.
   */
  rules?: TowerRules;
  /** Le marchand courant a déjà renouvelé son équipement. */
  merchantRerolled?: boolean;
  /** Palier sûr : un gardien vient de tomber, partir maintenant garde tous les éclats. */
  safeLeave?: boolean;
  /** Graine de la partie : les étages générés en découlent. */
  seed?: number;
  /** Ce que cache chaque porte en mode aléatoire, dans l'ordre des portes. */
  doorInfo?: TowerRoomInfo[];
  /** Événement en cours. */
  event?: { id: TowerEventId } | null;
  /** Malédictions acceptées : chacune renforce l'attaque des monstres. */
  curse?: number;
  /** Épreuve en cours : vague atteinte sur le total. On n'en fuit pas. */
  trial?: {
    wave: number;
    waves: number;
    /** Puissance de la salle, appliquée à chaque vague ; absente des parties d'avant ce réglage. */
    power?: number;
    powerReward?: boolean;
    /** La réussite paie comme un gardien. */
    reward?: boolean;
  } | null;
  /** Mercenaire engagé : il combat jusqu'à la fin de l'étage. */
  ally?: boolean;
  /** Réserve de la source commune du serveur, posée par le service avant chaque action. */
  fountainPool?: number;
  /** Or versé (positif) ou puisé (négatif) dans la source à cette action, que le service reporte. */
  fountainDelta?: number;
  /** Compétences du RPG non achetées au départ, qu'un mentor peut encore enseigner. */
  skillPool?: TowerSkill[];
  /** Compétences proposées par le mentor de la salle en cours (identifiants). */
  mentor?: string[];
  /** Malédictions choisies au départ, chacune contre plus d'éclats. */
  heat?: TowerHeat[];
  /** Ascension dont le fantôme vient d'être retrouvé : le service la marque comme reprise. */
  ghostTaken?: string | null;
  /** PV brûlés à la dernière action, sur un étage en feu. */
  burned?: number;
  /** Changement de temps à la dernière action, montré une seule fois. */
  weather?: 'mist_lifted' | null;
};

export type TowerRules = {
  floorGrowthPercent: number;
  bossEvery: number;
  blessingEvery: number;
  maxBlessings: number;
  shardsPerFloor: number;
  /** Éclats par salle résolue ; absent des parties d'avant ce réglage. */
  shardsPerRoom?: number;
  /** Absent : réglages par défaut du marchand. */
  merchant?: TowerMerchantSettings;
  /** Absent : la tour reprend au premier étage dessiné. */
  floorsAfter?: TowerFloorsAfter;
  /** Absent : les étages générés ont leur brouillard. */
  generatedFog?: boolean;
  /** Défi du jour : ambiance imposée à chaque étage, qui remplace celle de la carte. */
  floorModifier?: TowerFloorModifier;
};
