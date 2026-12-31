/**
 * Les cinq réglages de présentation, prouvés par exécution.
 *
 * Le reste de la suite couvre la route qui les écrit et le court-circuit V1/V2.
 * Ici on vérifie ce qui décide de l'apparence : que chaque valeur produise
 * réellement un rendu DIFFÉRENT, et non qu'elle soit simplement acceptée. Une
 * disposition qui rendrait la même image qu'une autre passerait toutes les
 * vérifications de type sans que personne ne voie la différence.
 *
 * ── Deuxième moitié du fichier (T12 à T21) ──
 * Les onze premiers tests ne touchent que des fonctions PURES : ils prouvent
 * que les valeurs existent, qu'elles se normalisent et qu'elles rendent des
 * images distinctes. Aucun ne prouve ce qui casse vraiment :
 *   — la règle « natif ou image », qui existe en trois versions différentes
 *     dans le dépôt (`dispositionNative` dans le service, `etatRenduNativement`
 *     dans l'écouteur, et le commentaire de `PanneauRendu` qui dit encore
 *     « le seul cas natif (GRID3 en V1) ») ;
 *   — la promesse écrite du mode FLAT : « AUCUN `UserSelectMenu` ici : pas de
 *     recherche dans le serveur » ;
 *   — l'isolation par serveur, que la clé `guildId String @id` garantit en base
 *     mais que rien ne garantit en mémoire ;
 *   — le fait que `{count}` et `{game}` ne sont PAS des jetons supportés.
 *
 * Ces règles ne sont pas exportées : `etatRenduNativement`, `rangeesPlates` et
 * `reecrirePanneau` sont privés à `events/tempVoice.ts`. On ne les observe donc
 * que sur la charge réellement envoyée à Discord — ce qui part en production.
 * Un test qui réimplémenterait la règle ne prouverait rien du tout.
 */
import { createHash } from 'node:crypto';
import path from 'node:path';
import { afterAll, describe, expect, mock, test } from 'bun:test';

import { completeModuleMock } from '../helpers/moduleMock.js';
import {
  DISPOSITIONS_ETAT,
  ecrireSurchargesPresentation,
  JEUX_COMPOSANTS,
  lireSurchargesPresentation,
  MODES_PANNEAU,
  normalizeTempVoiceGeneratorsInput,
  REPLIS_RESERVATION,
  TEINTES_ETAT,
} from '../../services/features/tempVoiceService';
import {
  rendreEtatPng,
  type DispositionImage,
  type TeinteImage,
} from '../../services/features/tempVoicePanelImage';
import { logger } from '../../utils/logger.js';

/** Les six valeurs du panneau, telles que la maquette les a arrêtées. */
const VALEURS = [
  { libelle: 'État', valeur: 'Ouvert', icone: 'ktb_unlock' },
  { libelle: 'Places', valeur: '3 / 8', icone: 'ktb_profile' },
  { libelle: 'Écriture', valeur: 'Fermé', icone: 'ktb_msg' },
  { libelle: 'Autorisés', valeur: '@VIP', icone: 'ktb_check' },
  { libelle: 'Bannis', valeur: '2', icone: 'ktb_ban' },
  { libelle: 'Réservé', valeur: '@Modérateur', icone: 'ktb_shield' },
];

const empreinte = (png: Buffer) => createHash('sha256').update(png).digest('hex');

describe('les valeurs de présentation sont bien celles de la maquette', () => {
  test('aucune valeur en trop, aucune qui manque', () => {
    expect([...MODES_PANNEAU]).toEqual(['CLASSIC', 'FLAT']);
    expect([...DISPOSITIONS_ETAT]).toEqual(['GRID3', 'GRID2', 'TABLE', 'CARDS']);
    expect([...TEINTES_ETAT]).toEqual(['NEUTRAL', 'DARK', 'LIGHT']);
    expect([...JEUX_COMPOSANTS]).toEqual(['V1', 'V2']);
    expect([...REPLIS_RESERVATION]).toEqual(['MEMBERS', 'ANY_ROLE', 'FORBIDDEN']);
  });
});

describe('chaque disposition rend une image DIFFÉRENTE', () => {
  test('les quatre dispositions ne se confondent pas deux à deux', async () => {
    const vues = new Map<string, DispositionImage>();
    for (const disposition of DISPOSITIONS_ETAT) {
      const png = await rendreEtatPng(VALEURS, disposition as DispositionImage, 'NEUTRAL');
      const cle = empreinte(png);
      // Deux dispositions qui rendent le même PNG : le réglage ne sert à rien.
      expect(vues.get(cle) ?? disposition).toBe(disposition);
      vues.set(cle, disposition as DispositionImage);
    }
    expect(vues.size).toBe(DISPOSITIONS_ETAT.length);
  }, 30_000);

  test('les trois teintes ne se confondent pas non plus', async () => {
    const vues = new Set<string>();
    for (const teinte of TEINTES_ETAT) {
      vues.add(empreinte(await rendreEtatPng(VALEURS, 'GRID3', teinte as TeinteImage)));
    }
    expect(vues.size).toBe(TEINTES_ETAT.length);
  }, 30_000);
});

/** Lignes `TempVoiceModPermissionsConfig`, UNE PAR SERVEUR : c'est la table qui
 *  porte les cinq colonnes de présentation, clé `guildId String @id`. Servir la
 *  même ligne à tout le monde rendrait T18 vert sans rien prouver. */
const lignesParServeur = new Map<string, Record<string, unknown> | null>();
/** Configuration serveur servie par le cache, une par serveur. */
const configsParServeur = new Map<string, Record<string, unknown> | null>();

const prismaMock = {
  tempVoiceModPermissionsConfig: {
    findUnique: mock(async (args: { where: { guildId: string } }) => lignesParServeur.get(args.where.guildId) ?? null),
    upsert: mock(async () => ({})),
  },
  tempVoiceAccessRequestConfig: {
    findUnique: mock(async () => null as Record<string, unknown> | null),
  },
  guildChannelRecord: { upsert: mock(async () => ({})), updateMany: mock(async () => ({})) },
  tempVoiceChannel: {
    findMany: mock(async () => [] as Array<Record<string, unknown>>),
    findUnique: mock(async () => null as Record<string, unknown> | null),
    create: mock(async () => ({})),
    update: mock(async () => ({})),
    delete: mock(async () => ({})),
  },
};

const cheminCache = path.resolve(import.meta.dir, '../../utils/cache.ts');
const mockCache = () => completeModuleMock(cheminCache, {
  getCachedGuild: mock(async (guildId: string) => configsParServeur.get(guildId) ?? null),
  cache: { invalidateGuild: mock(async () => undefined) },
});

const mocksModules: Array<[string, () => Record<string, unknown>]> = [
  ['../../utils/db', () => ({ default: prismaMock, prisma: prismaMock, prismaRead: prismaMock })],
  ['../../utils/cache', mockCache],
];

for (const [relatif, fabrique] of mocksModules) {
  mock.module(path.resolve(import.meta.dir, `${relatif}.ts`), fabrique);
  mock.module(path.resolve(import.meta.dir, `${relatif}.js`), fabrique);
}

/**
 * Les avertissements du module, sans `mock.module` sur `../../utils/logger`.
 *
 * `logger` est un objet partagé : on remplace la seule méthode qu'on observe et
 * on la rend en fin de fichier. Mocker le module entier ferait disparaître ses
 * autres exports pour les fichiers de test chargés ensuite.
 */
const avertissements: string[] = [];
const warnOriginal = logger.warn;
logger.warn = ((_tag: string, ...args: unknown[]) => {
  avertissements.push(args.map((a) => (a instanceof Error ? a.message : String(a))).join(' '));
}) as typeof logger.warn;
afterAll(() => { logger.warn = warnOriginal; });
const GEN_ADDITIONNEL = '400000000000000002';

describe('les surcharges dans le JSON du générateur', () => {

  test('les deux écritures sont lues, et une absence ne pose jamais de clé', () => {
    expect(lireSurchargesPresentation({
      panelMode: 'FLAT', stateLayout: 'CARDS', stateColors: 'LIGHT',
      panelComponents: 'V1', reservationFallbackMode: 'MEMBERS',
    })).toEqual({
      mode: 'FLAT', disposition: 'CARDS', teinte: 'LIGHT',
      composants: 'V1', repliReservation: 'MEMBERS',
    });
    // Forme applicative acceptée aussi, comme `normaliserReglagesPresentation`.
    expect(lireSurchargesPresentation({ mode: 'FLAT' })).toEqual({ mode: 'FLAT' });
    // `Object.keys` et non `toEqual({})`, qui passerait aussi avec cinq clés à
    // `undefined` — or celles-là écraseraient le réglage du serveur.
    for (const raw of [null, undefined, 42, 'texte', [], {}]) {
      expect(Object.keys(lireSurchargesPresentation(raw))).toEqual([]);
    }
  });

  test('un enregistrement du dashboard ne perd PAS les surcharges déjà posées', () => {
    // Le vrai risque : `normalizeTempVoiceGeneratorsInput` reconstruit un objet
    // neuf et laisse tomber ce qu'il ne nomme pas. Toucher au gabarit de nom
    // d'un générateur effacerait alors sa présentation, sans rien afficher.
    const [stocke] = normalizeTempVoiceGeneratorsInput([{
      channelId: GEN_ADDITIONNEL,
      nameTemplate: 'Salon de {user}',
      panelMode: 'FLAT',
      stateColors: 'DARK',
      panelComponents: 'PAS_UNE_VALEUR',
    }]);

    expect(stocke?.panelMode).toBe('FLAT');
    expect(stocke?.stateColors).toBe('DARK');
    // La valeur hors énumération ne ressort pas : clé absente = hérite.
    expect('panelComponents' in (stocke ?? {})).toBe(false);
    // Et le tour complet redonne ce qui a été écrit.
    expect(ecrireSurchargesPresentation(lireSurchargesPresentation(stocke)))
      .toEqual({ panelMode: 'FLAT', stateColors: 'DARK' });
  });
});
