import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { auditUserOf, fail, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import { getCachedFeatureAccess } from '../featureGate.js';
import { getGuildName, pushAudit } from '../../../shared.js';
import {
  createAbsence,
  updateAbsenceStatus,

  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
} from '../../../../services/staff/staffLeadershipService.js';
import {
  getStaffMember,
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
  
} from '../../../../services/staff/staffManagementService.js';

export function createAbsencesRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.post(`${base}/absences`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const auditUser = auditUserOf(c);
    try {
      const body = await readBody<{
        staffUserId?: string;
        type: string;
        startDate: string;
        endDate?: string;
        reason: string;
        superiorUserId: string;
        message?: string;
        confirmIndefinite?: boolean;
        notifyOnMention?: boolean;
      }>(c);

      const staffUserId = body?.staffUserId?.trim() || user.userId;
      const type = body?.type?.trim();
      const reason = body?.reason?.trim();
      const superiorUserId = body?.superiorUserId?.trim();

      if (!type || !body?.startDate || !reason || !superiorUserId) {
        return send(c, { error: 'type, startDate, reason et superiorUserId sont obligatoires' }, 400);
      }

      if (!access.canManageSettings && staffUserId !== user.userId) {
        return send(c, { error: 'Vous ne pouvez créer des absences que pour vous-même.' }, 403);
      }

      if (staffUserId === superiorUserId) {
        return send(c, { error: 'Vous devez sélectionner un supérieur différent du membre absent' }, 400);
      }

      const staffMember = await getStaffMember(guildId, staffUserId);
      if (!staffMember) {
        return send(c, { error: 'Le staff ciblé est introuvable' }, 404);
      }

      // Le destinataire (tuteur, fondateur ou grade egal/superieur) est
      // verifie par createAbsence : le fondateur peut ne pas etre au staff.
      const startDate = new Date(body.startDate);
      const endDate = body.endDate ? new Date(body.endDate) : undefined;

      if (Number.isNaN(startDate.getTime()) || (endDate && Number.isNaN(endDate.getTime()))) {
        return send(c, { error: 'Date invalide' }, 400);
      }

      if (endDate && endDate < startDate) {
        return send(c, { error: 'La date de fin doit être postérieure ou égale à la date de début' }, 400);
      }

      if (!endDate && !body.confirmIndefinite) {
        return send(c, { error: "Confirmez explicitement l'absence indéterminée" }, 400);
      }

      const absence = await createAbsence({
        guildId,
        staffMemberId: staffMember.id,
        startDate,
        endDate,
        reason,
        type,
        message: body.message,
        superiorUserId,
        notifyOnMention: body?.notifyOnMention === true,
      });

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Création absence',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Absence ${absence.id} créée pour ${staffUserId} (${type})`,
        channelId: null,
      });

      return send(c, { absence }, 201);
    } catch (err) {
      logger.error('StaffAPI', 'Error creating absence:', err);
      return fail(c, err, "Erreur lors de la création de l'absence", 'StaffAPI');
    }
  });

  router.patch(`${base}/absences/:absenceId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const auditUser = auditUserOf(c);
    const absenceId = c.req.param('absenceId');
    try {
      const body = await readBody<{
        status: 'ACKNOWLEDGED' | 'APPROVED' | 'REJECTED' | 'CANCELED' | 'ENDED';
        note?: string;
      }>(c);

      // La garde globale laisse passer ce PATCH sans élever les droits : décider
      // demande « Modérer » ou « Configurer » sur Absences, comme au centre de gestion,
      // ou d'être le supérieur choisi pour une absence qui attend sa validation.
      if (!access.canManageSettings) {
        const { absences } = await getCachedFeatureAccess(client, guildId, access, user.userId);
        if (!absences?.canModerate && !absences?.canConfigure) {
          const pending = await prisma.staffAbsence.findFirst({
            where: { id: absenceId, guildId, status: 'PENDING', superiorUserId: user.userId },
            select: { id: true },
          });
          if (!pending || (body?.status !== 'APPROVED' && body?.status !== 'REJECTED')) {
            return send(c, { error: "Accès refusé. Décision d'absence non autorisée." }, 403);
          }
        }
      }

      if (!body?.status) {
        return send(c, { error: 'status est obligatoire' }, 400);
      }

      const allowedStatuses = new Set(['ACKNOWLEDGED', 'APPROVED', 'REJECTED', 'CANCELED', 'ENDED']);
      if (!allowedStatuses.has(body.status)) {
        return send(c, { error: 'Status absence invalide' }, 400);
      }

      const existingAbsence = await prisma.staffAbsence.findFirst({
        where: { id: absenceId, guildId },
        select: { id: true }
      });
      if (!existingAbsence) {
        return send(c, { error: 'Absence introuvable' }, 404);
      }

      const absence = await updateAbsenceStatus(guildId, absenceId, body.status, user.userId, body.note);

      await pushAudit(guildId, {
        user: auditUser,
        action: `Décision absence (${body.status})`,
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Absence ${absenceId} mise au statut ${body.status}`,
        channelId: null,
      });

      return send(c, { absence });
    } catch (err) {
      logger.error('StaffAPI', 'Error updating absence status:', err);
      return fail(c, err, "Erreur lors de la mise à jour de l'absence", 'StaffAPI');
    }
  });

  return router;
}

