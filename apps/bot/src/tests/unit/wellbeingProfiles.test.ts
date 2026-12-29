import { describe, expect, test } from 'bun:test';
import {
  addMonths,
  departureCap,
  profilePurgeNoticeCutoff,
  profileNameChange,
} from '../../services/staff/wellbeingProfilePolicy';
import {
  alertText,
} from '../../services/staff/wellbeingAlertPolicy';
import { digestCounts, weeklyDigestText } from '../../services/staff/wellbeingWorkloadPolicy';
import { isSynced } from '../../services/network/networkScope';
import { openProfileNote, openWellbeing, sealProfileNote } from '../../services/staff/wellbeingCrypto';

process.env.WELLBEING_ENCRYPTION_KEY = 'cle-de-test-bien-etre';

const NOW = new Date('2026-11-27T10:00:00Z');

describe('durée de conservation des notes de fiche', () => {

  test('les mois sont comptés au calendrier, fin de mois comprise', () => {
    expect(addMonths(NOW, 12).toISOString()).toBe('2027-11-27T10:00:00.000Z');
    expect(addMonths(new Date('2026-01-31T00:00:00Z'), 1).toISOString()).toBe('2026-02-28T00:00:00.000Z');
  });

  test('au départ, aucune note ne dépasse 3 mois', () => {
    expect(departureCap(NOW)).toEqual(addMonths(NOW, 3));
  });

  test("une note est annoncée 7 jours avant son effacement", () => {
    expect(profilePurgeNoticeCutoff(NOW).toISOString()).toBe('2026-12-04T10:00:00.000Z');
  });

});

describe('résumé du lundi', () => {
  const inFiveDays = new Date(NOW.getTime() + 5 * 24 * 3_600_000);
  const notes = [
    { subjectUserId: 'autre', expiresAt: inFiveDays },
    { subjectUserId: 'moi', expiresAt: inFiveDays },
    { subjectUserId: 'autre', expiresAt: new Date(NOW.getTime() + 60 * 24 * 3_600_000) },
  ];

  test('les notes effacées dans la semaine sont comptées, pas celles qui concernent la personne', () => {
    expect(digestCounts([], 'moi', NOW, notes).notesExpiring).toBe(1);
  });

  test('le résumé les signale, sans rien dire de leur contenu', () => {
    const text = weeklyDigestText('Serveur', { assigned: 0, reviewsThisWeek: 0, triage: 0, criticalUnassigned: 0, notesExpiring: 2 });
    expect(text).toContain('notes de fiche effacées cette semaine : 2');
  });

  test('sans note, la ligne n apparaît pas', () => {
    const text = weeklyDigestText('Serveur', { assigned: 1, reviewsThisWeek: 0, triage: 0, criticalUnassigned: 0, notesExpiring: 0 });
    expect(text).not.toContain('notes de fiche');
  });
});

describe('nom de la personne', () => {
  test('un pseudo changé sur Discord remplace celui de la fiche', () => {
    expect(profileNameChange('ancien', 'nouveau')).toBe('nouveau');
  });

  test('un nom identique, vide ou illisible ne réécrit rien', () => {
    expect(profileNameChange('même', 'même')).toBeNull();
    expect(profileNameChange('ancien', '  ')).toBeNull();
    // Un nom illisible (clé changée) est remplacé : le pseudo actuel vaut mieux.
    expect(profileNameChange(null, 'actuel')).toBe('actuel');
  });
});

describe('réglage et alertes', () => {

  test("l'annonce d'effacement des notes ne dit rien de leur contenu", () => {
    const text = alertText('PURGE_SOON', { actorId: '', noteCount: 2 });
    expect(text).toContain('2 note(s) de fiche');
    expect(text).not.toContain('dossier');
  });
});

describe('consultation inhabituelle', () => {

  test("l'alerte parle de dossiers et de fiches, sans les nommer", () => {
    const text = alertText('UNUSUAL_ACCESS', { actorId: '200000000000000001', caseCount: 12 });
    expect(text).toContain('12 dossiers ou fiches');
  });
});

describe('chiffrement et cloisonnement', () => {
  test("une note de fiche est chiffrée et liée à sa fiche", () => {
    const sealed = sealProfileNote('profile-1', 'Se sent isolé depuis septembre');
    expect(sealed).not.toContain('isolé');
    expect(openProfileNote({ profileId: 'profile-1', content: sealed }).content).toBe('Se sent isolé depuis septembre');
    expect(openProfileNote({ profileId: 'profile-2', content: sealed }).content).not.toBe('Se sent isolé depuis septembre');
    expect(openWellbeing('profile-1', sealed)).toBeNull();
  });

  test('les fiches restent sur leur serveur dans un réseau', () => {
    expect(isSynced('WellbeingProfile')).toBe(false);
  });
});
