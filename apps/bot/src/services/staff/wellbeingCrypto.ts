/**
 * Chiffrement au repos des dossiers de la cellule de suivi.
 *
 * Titre, personne concernée, résumé et notes peuvent révéler des données de
 * santé ou des conflits : ils sont chiffrés en base, chaque chiffré étant lié
 * à son serveur (dossier) ou à son dossier (note). Une copie de la base, un export brut ou une ligne recopiée sur
 * un autre serveur ne donnent rien de lisible.
 *
 * La clé vient de `WELLBEING_ENCRYPTION_KEY`, à défaut de `JWT_SECRET`. La
 * changer rend les dossiers existants illisibles.
 *
 * Les textes écrits avant le chiffrement restent en clair et se relisent tels
 * quels : seuls les nouveaux dossiers et les nouvelles notes sont chiffrés.
 */
import { createSecretBox } from '../../utils/secretBox.js';

const box = createSecretBox('kotbo-wellbeing', ['WELLBEING_ENCRYPTION_KEY', 'JWT_SECRET']);
const UNREADABLE = '[contenu illisible]';

export function sealWellbeing(guildId: string, plain: string): string {
  return box.seal(plain, guildId);
}

export function openWellbeing(guildId: string, stored: string): string | null {
  return box.open(stored, guildId);
}

export function openNote<T extends { caseId: string; content: string; originalContent?: string | null }>(note: T): T {
  const context = `case:${note.caseId}`;
  return {
    ...note,
    content: box.open(note.content, context) ?? UNREADABLE,
    // Note corrigée : sa première version, chiffrée de la même façon.
    ...(note.originalContent ? { originalContent: box.open(note.originalContent, context) ?? UNREADABLE } : {}),
  };
}

/**
 * Note de fiche et motif de sa prolongation : liés à leur fiche, comme une
 * note l'est à son dossier, pour que l'export RGPD les relise sans le serveur.
 */
export function sealProfileNote(profileId: string, content: string): string {
  return box.seal(content, `profile:${profileId}`);
}

export function openProfileNote<T extends { profileId: string; content: string; extendedReason?: string | null }>(note: T): T {
  const context = `profile:${note.profileId}`;
  return {
    ...note,
    content: box.open(note.content, context) ?? UNREADABLE,
    ...(note.extendedReason ? { extendedReason: box.open(note.extendedReason, context) ?? UNREADABLE } : {}),
  };
}

