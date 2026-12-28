/**
 * Fiches confidentielles de la cellule de suivi : ce que la cellule sait
 * d'une personne, en notes datées, sans rien à traiter. Les règles de
 * conservation sont dans wellbeingProfilePolicy.ts.
 *
 * Mêmes garde-fous que les dossiers : réservé à la cellule, connexion récente
 * pour lire, jamais sa propre fiche, lectures tracées au journal.
 */
import { Hono, type Context } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { fail, guildRoute, send } from '../../../hono/dashboard/kit.js';
import { READ_ALERT_COOLDOWN_MS, forgetStale } from '../../../../services/staff/wellbeingAlertPolicy.js';
import { isCaseSubject, shouldRecordView } from '../../../../services/staff/wellbeingCasePolicy.js';
import {
  PROFILE_SELF_REFUSAL,
} from '../../../../services/staff/wellbeingProfilePolicy.js';
import { openProfileHeader, openProfileNote } from '../../../../services/staff/wellbeingCrypto.js';
import {
  SNOWFLAKE_RE,
  audit,
  checkUnusualAccess,
  recordProfileOpening,
  resolveWellbeingRole,
  staleSession,
} from './wellbeingShared.js';

const NOT_FOUND = 'Fiche introuvable.';

/** Dernière consultation tracée, par serveur, par personne et par fiche. */
const lastViewAt = new Map<string, number>();

/** Personne visée par l'URL : un id invalide est introuvable, sa propre fiche est refusée en le disant. */
type Subject = { ok: true; id: string } | { ok: false; status: 403 | 404; error: string };

function subjectOf(c: Context): Subject {
  const subjectUserId = c.req.param('subjectUserId') ?? '';
  if (!SNOWFLAKE_RE.test(subjectUserId)) return { ok: false, status: 404, error: NOT_FOUND };
  if (isCaseSubject(subjectUserId, c.var.dashboardUser.userId)) return { ok: false, status: 403, error: PROFILE_SELF_REFUSAL };
  return { ok: true, id: subjectUserId };
}

export function createWellbeingProfilesRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/wellbeing/profiles';
  const gate = guildRoute(client);

  router.get(`${base}/:subjectUserId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const stale = staleSession(c);
      if (stale) return stale;
      const state = await resolveWellbeingRole(client, guildId, user.userId);
      if (!state.canWriteCases) return send(c, { error: 'Réservé à la cellule de suivi.' }, 403);
      const subject = subjectOf(c);
      if (!subject.ok) return send(c, { error: subject.error }, subject.status);
      const subjectUserId = subject.id;
      const profile = await prisma.wellbeingProfile.findUnique({
        where: { guildId_subjectUserId: { guildId, subjectUserId } },
        include: { notes: { orderBy: { createdAt: 'asc' } } },
      });
      if (!profile) return send(c, { profile: null });

      const key = `${guildId}:${user.userId}:${profile.id}`;
      const now = new Date();
      const last = lastViewAt.get(key);
      if (shouldRecordView(last === undefined ? null : new Date(last), now)) {
        lastViewAt.set(key, now.getTime());
        forgetStale(lastViewAt, now.getTime(), READ_ALERT_COOLDOWN_MS);
        await audit(client, c, guildId, 'Consultation fiche Cellule de suivi', `Fiche ${profile.id} ouverte.`, 'Sécurité');
        recordProfileOpening(guildId, user.userId, now);
        await checkUnusualAccess(client, c, guildId, state.config, now);
      }
      return send(c, { profile: { ...openProfileHeader(profile), notes: profile.notes.map((note) => openProfileNote(note)) } });
    } catch (err) {
      logger.error('WellbeingAPI', 'Error reading profile:', err);
      return fail(c, err, 'Erreur lors du chargement de la fiche.', 'WellbeingAPI');
    }
  });

  return router;
}
