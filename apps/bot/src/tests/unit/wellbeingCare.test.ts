import { describe, expect, test } from 'bun:test';
import { DEFAULT_ALERT_EVENTS, WELLBEING_ALERT_EVENTS, alertText } from '../../services/staff/wellbeingAlertPolicy';
import {
  MAX_REPORTER_MESSAGES,
  cleanResources,
  reporterCanWrite,
  resourcesForLocale,
  trackingThread,
} from '../../services/staff/wellbeingReportPolicy';
import {
  REFERENT_OVERLOAD_ACTIVE,
  weeklyDigestText,
  weeklyDue,
} from '../../services/staff/wellbeingWorkloadPolicy';
import {
  DISTRESS_COOLDOWN_MS,
  detectDistress,
  shouldSignalDistress,
} from '../../services/staff/wellbeingWatchPolicy';

const HOUR = 3_600_000;
const NOW = new Date('2026-11-25T12:00:00Z');

describe('ressources par langue', () => {
  const resources = cleanResources([
    { label: '3114', phone: '3114', locale: 'fr' },
    { label: '988 Lifeline', phone: '988', locale: 'en' },
    { label: 'Charte du serveur', url: 'https://example.org' },
    { label: 'Inconnue', locale: 'français' },
  ]);

  test('une langue invalide est retirée, la ressource reste pour tous', () => {
    expect(resources.map((r) => r.locale)).toEqual(['fr', 'en', null, null]);
  });

  test('un membre voit les ressources de sa langue et celles pour tous', () => {
    expect(resourcesForLocale(resources, 'fr').map((r) => r.label)).toEqual(['3114', 'Charte du serveur', 'Inconnue']);
    expect(resourcesForLocale(resources, 'en-US').map((r) => r.label)).toEqual(['988 Lifeline', 'Charte du serveur', 'Inconnue']);
  });

  test('sans rien pour sa langue, il voit tout plutôt que rien', () => {
    const onlyFr = cleanResources([{ label: '3114', phone: '3114', locale: 'fr' }]);
    expect(resourcesForLocale(onlyFr, 'de').map((r) => r.label)).toEqual(['3114']);
  });
});

describe('prise de nouvelles après clôture', () => {

  test("le rappel ne dit rien du dossier", () => {
    const text = alertText('REMINDER', { actorId: '', reminder: 'follow_up', days: 30 });
    expect(text).toContain('30');
    expect(text).toContain('nouvelles');
  });
});

describe('fil anonyme avec le signaleur', () => {
  test("le signaleur n'écrit plus sur un dossier fermé ou supprimé, ni au-delà de la limite", () => {
    expect(reporterCanWrite({ status: 'OPEN', deletedAt: null }, 0)).toBe(true);
    expect(reporterCanWrite({ status: 'CLOSED', deletedAt: null }, 0)).toBe(false);
    expect(reporterCanWrite({ status: 'OPEN', deletedAt: NOW }, 0)).toBe(false);
    expect(reporterCanWrite({ status: 'OPEN', deletedAt: null }, MAX_REPORTER_MESSAGES)).toBe(false);
  });

  test('le suivi montre les derniers échanges, du plus ancien au plus récent', () => {
    const messages = Array.from({ length: 8 }, (_, i) => ({ fromReporter: i % 2 === 0, content: `m${i}`, createdAt: new Date(NOW.getTime() + i) }));
    expect(trackingThread(messages, 3).map((msg) => msg.content)).toEqual(['m5', 'm6', 'm7']);
  });

  test("l'alerte d'un nouveau message ne nomme personne", () => {
    const text = alertText('REPORT', { actorId: '', followUp: true });
    expect(text).not.toContain('<@');
    expect(text).toContain('message');
  });
});

describe('mots de détresse', () => {
  test('repère les formulations courantes, accents et majuscules compris', () => {
    expect(detectDistress("J'ai ENVIE DE MOURIR ce soir")).toBe(true);
    expect(detectDistress('je pense à me suicider')).toBe(true);
    expect(detectDistress('i want to kill myself')).toBe(true);
    expect(detectDistress("j'ai plus envie de vivre")).toBe(true);
    expect(detectDistress('j’ai envie d’en finir')).toBe(true);
  });

  test("ignore les phrases anodines qui s'en approchent", () => {
    expect(detectDistress('ce boss va me tuer de rire')).toBe(false);
    expect(detectDistress('je vais mourir de rire')).toBe(false);
    expect(detectDistress("j'ai envie de mourir de rire")).toBe(false);
    expect(detectDistress('on va en finir avec ce boss')).toBe(false);
    expect(detectDistress('ça va me faire du mal au portefeuille')).toBe(false);
    expect(detectDistress("I'm going to die in this raid")).toBe(false);
    expect(detectDistress('I hurt myself playing football')).toBe(false);
    expect(detectDistress('on a fini la quête')).toBe(false);
    expect(detectDistress('')).toBe(false);
  });

  test('un même membre ne déclenche qu’un signal par jour', () => {
    expect(shouldSignalDistress(undefined, NOW.getTime())).toBe(true);
    expect(shouldSignalDistress(NOW.getTime() - DISTRESS_COOLDOWN_MS + 1, NOW.getTime())).toBe(false);
    expect(shouldSignalDistress(NOW.getTime() - DISTRESS_COOLDOWN_MS, NOW.getTime())).toBe(true);
  });

  test("l'alerte est cochée par défaut et ne nomme pas le membre", () => {
    expect(WELLBEING_ALERT_EVENTS).toContain('DISTRESS');
    expect(DEFAULT_ALERT_EVENTS).toContain('DISTRESS');
    const text = alertText('DISTRESS', { actorId: '200000000000000001' });
    expect(text).not.toContain('<@');
  });

  test("l'alerte de sanction ne dit ni qui ni pourquoi", () => {
    const text = alertText('SANCTION_SIGNAL', { actorId: '200000000000000001' });
    expect(text).toContain('<@200000000000000001>');
    expect(text).not.toContain('dossier de');
  });
});

describe('charge des référents', () => {

  test('le résumé du lundi prévient un référent surchargé', () => {
    const text = weeklyDigestText('Serveur', { assigned: REFERENT_OVERLOAD_ACTIVE, reviewsThisWeek: 0, triage: 0, criticalUnassigned: 0 });
    expect(text).toContain('collègue');
    const calm = weeklyDigestText('Serveur', { assigned: 1, reviewsThisWeek: 0, triage: 0, criticalUnassigned: 0 });
    expect(calm).not.toContain('collègue');
  });
});

describe('envoi hebdomadaire', () => {
  test('part le lundi à partir de l’heure prévue, une fois par semaine', () => {
    const monday = new Date('2026-11-23T10:00:00Z');
    expect(weeklyDue(null, monday, 10)).toBe(true);
    expect(weeklyDue(null, new Date('2026-11-23T09:00:00Z'), 10)).toBe(false);
    expect(weeklyDue(null, new Date('2026-11-24T10:00:00Z'), 10)).toBe(false);
    expect(weeklyDue(new Date(monday.getTime() - HOUR), monday, 10)).toBe(false);
  });
});

describe('signal aux modérateurs', () => {
  test('le message au modérateur ne dit rien du dossier', async () => {
    const { sanctionModeratorText } = await import('../../services/staff/wellbeingWatchPolicy');
    const text = sanctionModeratorText();
    expect(text).toContain('cellule');
    expect(text).not.toContain('<@');
  });
});

describe('anonymat de la commande de la cellule', () => {
  test("le journal des commandes n'inscrit pas /confidentiel ni ses arguments", async () => {
    const { readFileSync } = await import('node:fs');
    const { join } = await import('node:path');
    const source = readFileSync(join(import.meta.dir, '../../index.ts'), 'utf-8');
    const auditBlock = source.slice(source.lastIndexOf('if (', source.indexOf('interaction.options.data.map')), source.indexOf('interaction.options.data.map'));
    expect(auditBlock).toContain('interaction.commandName !== WELLBEING_COMMAND');
  });
});
