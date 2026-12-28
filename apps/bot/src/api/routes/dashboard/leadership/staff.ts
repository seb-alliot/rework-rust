import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import { errorMessage } from '../../../../utils/errors.js';
import prisma from '../../../../utils/db.js';
import { applyStaffSeparators } from '../../../../services/staff/staffSeparatorService.js';
import { resolveMemberAvatarUrl } from '../../../../services/moderation/memberIdentityService.js';
import { logger } from '../../../../utils/logger.js';
import { COLORS } from '../../../../utils/embeds.js';
import { getGuildName, pushAudit, safePushAudit, describeUnknownError, resolveFeatureAccessMap } from '../../../shared.js';
import {
  createPoll,
  createManagerNote,
  
  
  
  
  
  
  
  
  
  
  
} from '../../../../services/staff/staffLeadershipService.js';
import { notify, notifyMany } from '../../../../services/notifications/notifyService.js';
import {
  getStaffMember,
  addStaffMember,
  updateStaffGrade,
  removeStaffMember,
  setStaffSuspension,
  issueStaffWarning,
  blacklistStaff,
  createTestingPeriod,
  
  
  getStaffRoles,
  createStaffHierarchy,
  updateStaffHierarchy,
  deleteStaffHierarchy,
  addMemberToHierarchy,
  removeMemberFromHierarchy,
  syncStaffHierarchyMembershipsThrottled,
  importRoleMembers,
} from '../../../../services/staff/staffManagementService.js';
import { canViewFeatureSection } from '../featureGate.js';
import { poleScopeDenial } from '../../../../services/staff/poleScope.js';
import { type OverwriteResolvable, Client, ChannelType, PermissionFlagsBits, EmbedBuilder, TextChannel } from 'discord.js';

import { fail, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import { saveStaffListPanel } from '../../../../services/staff/staffListPanelService.js';
import { publicErrorMessage } from '../../../../utils/publicError.js';
export function createStaffRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const staffAccess = createMiddleware(async (c, next) => {
    const access = c.var.effectiveAccess;
    const isModerator = access.level === 'admin' || access.level === 'moderator';
    if (!isModerator) return send(c, { error: 'Accès modérateur requis' }, 403);

    const method = c.req.method;
    // Sous-section visée : le segment qui suit `/staff/`.
    const [section, sub] = c.req.path.split('/staff/')[1]?.split('/') ?? [];
    const isMentorReportPost = section === 'mentor-reports' && method === 'POST';
    // La route verifie elle-meme que la personne fait partie du staff.
    const isOwnResignationPost = section === 'resignations' && !sub && method === 'POST';
    // Créer un sondage et voter sont ouverts à tout le staff : les deux routes le vérifient.
    const isStaffPollPost = section === 'polls' && method === 'POST' && (!sub || sub === 'vote');
    if (method !== 'GET' && !isMentorReportPost && !isOwnResignationPost && !isStaffPollPost) {
      let hasConfigurePermission = access.level === 'admin';

      if (!hasConfigurePermission) {
        const guildId = c.req.param('guildId')!;
        const userId = c.var.dashboardUser.userId;
        const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
        const member = discordGuild ? await discordGuild.members.fetch(userId).catch(() => null) : null;
        const roleIds = member ? Array.from(member.roles.cache.keys()) : [];
        const featureAccess = await resolveFeatureAccessMap(client, guildId, access, userId, roleIds);

        // La matrice des acces separe « Configurer » de « Supprimer » : une
        // requete qui efface demande le second droit, les autres le premier.
        const right = (feature?: { canConfigure: boolean; canDelete: boolean }) =>
          !!(method === 'DELETE' ? feature?.canDelete : feature?.canConfigure);

        if (section === 'roles') {
          hasConfigurePermission = right(featureAccess.staff_roles);
        } else if (section === 'members' || section === 'list-panels') {
          hasConfigurePermission = right(featureAccess.staff_directory);
        } else if (section === 'warnings') {
          hasConfigurePermission = right(featureAccess.discipline);
        } else if (section === 'blacklist') {
          hasConfigurePermission = right(featureAccess.discipline);
        } else if (section === 'config') {
          hasConfigurePermission = right(featureAccess.staff_roles) || right(featureAccess.staff_directory);
        } else if (section === 'hierarchies' || section === 'clearance-levels') {
          hasConfigurePermission = right(featureAccess.staff_roles);
        }
      }

      if (!hasConfigurePermission) {
        return send(c, {
          error: method === 'DELETE'
            ? 'Accès administrateur ou permission de suppression requise'
            : 'Accès administrateur ou permission de configuration requise',
        }, 403);
      }

      if (access.level !== 'admin' && section !== 'resignations') {
        // Le corps reste lisible par la route : Hono le garde en cache.
        const parsed: unknown = await c.req.text().then((raw) => JSON.parse(raw)).catch(() => null);
        const denial = await poleScopeDenial(c.req.param('guildId')!, c.var.dashboardUser.userId, {
          method,
          path: c.req.path.split('/staff/')[1]?.split('/') ?? [],
          body: parsed && typeof parsed === 'object' ? parsed as Record<string, unknown> : {},
        });
        if (denial) return send(c, { error: denial, code: 'pole_scope' }, 403);
      }
    }
    await next();
  });
  const gate = [...guildRoute(client), staffAccess] as const;

  // L'échec Discord (permission, hiérarchie des rôles) ne doit pas faire échouer l'enregistrement de la hiérarchie.
  const runSeparators = async (guildId: string) => {
    try {
      return { separators: await applyStaffSeparators(client, guildId), separatorError: undefined };
    } catch (err) {
      return { separators: undefined, separatorError: publicErrorMessage(err, 'Séparateurs non appliqués', 'StaffAPI') };
    }
  };

  /**
   * Le niveau `moderator` couvre tout le staff, jusqu'au plus bas grade, et
   * la garde laisse ce segment ouvert parce que Reunions, Planning et
   * Tutorat y lisent l'effectif. Les lectures qui portent une section
   * precise la reverifient donc ici.
   */
  const helpers = (c: Context) => ({
    canView: (featureKey: string) =>
      canViewFeatureSection(client, c.req.param('guildId')!, c.var.effectiveAccess, c.var.dashboardUser.userId, featureKey),
    denySection: () => send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès à cette section.', code: 'feature_denied' }, 403),
  });

  // Panneaux « liste du staff » : GET|POST /staff/list-panels, PATCH|DELETE /staff/list-panels/:id
  const listPanelFailure = (c: Context, err: unknown) => {
    logger.error('StaffAPI', 'Error on staff list panel:', err);
    return fail(c, err, 'Erreur sur le panneau de la liste du staff', 'StaffAPI');
  };
  router.post(`${base}/staff/list-panels`, ...gate, async (c) => {
    try {
      return send(c, { panel: await saveStaffListPanel(c.req.param('guildId'), (await readBody(c)) ?? {}) }, 201);
    } catch (err) {
      return listPanelFailure(c, err);
    }
  });
  router.patch(`${base}/staff/list-panels/:panelId`, ...gate, async (c) => {
    try {
      return send(c, { panel: await saveStaffListPanel(c.req.param('guildId'), (await readBody(c)) ?? {}, c.req.param('panelId')) });
    } catch (err) {
      return listPanelFailure(c, err);
    }
  });

  router.get(`${base}/staff/discord-members`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const rawQuery = (c.req.query('q') ?? c.req.query('query') ?? '').trim();
      const staffOnly = (c.req.query('staffOnly') ?? null) === 'true';
      const parsedLimit = Number(c.req.query('limit') ?? '12');
      const limit = Number.isFinite(parsedLimit)
        ? Math.min(25, Math.max(1, Math.trunc(parsedLimit)))
        : 12;

      const discordGuild = client.guilds.cache.get(guildId)
        ?? await client.guilds.fetch(guildId).catch(() => null);

      if (!discordGuild) {
        return send(c, { error: 'Serveur Discord introuvable' }, 404);
      }

      const mentionMatch = rawQuery.match(/<@!?(\d{15,25})>/);
      const directId = mentionMatch?.[1] ?? (/^\d{15,25}$/.test(rawQuery) ? rawQuery : null);

      let candidates = [] as Array<{
        id: string;
        username: string;
        displayName: string | null;
        userTag: string | null;
        avatarUrl: string | null;
        roleIds: string[];
      }>;

      if (directId) {
        const member = await discordGuild.members.fetch(directId).catch(() => null);
        if (member && !member.user.bot) {
          candidates = [{
            id: member.user.id,
            username: member.user.username,
            displayName: member.displayName ?? null,
            userTag: member.user.tag ?? null,
            avatarUrl: resolveMemberAvatarUrl(member, 256),
            roleIds: member.roles.cache
              .map((role) => role.id)
              .filter((roleId) => roleId !== discordGuild.roles.everyone.id),
          }];
        }
      } else if (rawQuery) {
        const query = rawQuery.replace(/^@+/, '').trim();
        const members = await discordGuild.members.search({ query, limit }).catch(() => null);

        candidates = members
          ? members
            .filter((member) => !member.user.bot)
            .map((member) => ({
              id: member.user.id,
              username: member.user.username,
              displayName: member.displayName ?? null,
              userTag: member.user.tag ?? null,
              avatarUrl: resolveMemberAvatarUrl(member, 256),
              roleIds: member.roles.cache
                .map((role) => role.id)
                .filter((roleId) => roleId !== discordGuild.roles.everyone.id),
            }))
          : [];
      }

      if (staffOnly) {
        const staffMembers = await prisma.staffMember.findMany({
          where: { guildId },
          select: { userId: true }
        });
        const staffUserIds = new Set(staffMembers.map(m => m.userId));
        candidates = candidates.filter(c => staffUserIds.has(c.id));
      }

      const members = candidates
        .sort((a, b) => (a.displayName || a.username).localeCompare((b.displayName || b.username), 'fr'))
        .slice(0, limit);

      return send(c, { members });
    } catch (err) {
      logger.error('StaffAPI', 'Error searching Discord members:', err);
      return fail(c, err, 'Erreur lors de la recherche des membres Discord', 'StaffAPI');
    }
  });

  router.get(`${base}/staff/members`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const { canView } = helpers(c);
    try {
      await syncStaffHierarchyMembershipsThrottled(guildId).catch(() => null);

      const members = await prisma.staffMember.findMany({
        where: { guildId },
        include: {
          warnings: { where: { isActive: true } },
          blacklistEntries: { where: { isActive: true } },
          testingPeriods: { where: { status: 'ONGOING' } },
          hierarchyGrades: { include: { hierarchy: true } },
        },
        orderBy: { grade: 'asc' },
      });

      // Absences et Planning ne regardent que la presence d'une blacklist
      // ou d'une periode d'essai pour filtrer l'effectif : sans le droit,
      // on garde cette presence et on retire le motif et le detail.
      const [seesDiscipline, seesTutoring] = await Promise.all([canView('discipline'), canView('tutoring')]);
      return send(c, {
        members: members.map((member) => ({
          ...member,
          warnings: seesDiscipline ? member.warnings : [],
          blacklistEntries: seesDiscipline
            ? member.blacklistEntries
            : member.blacklistEntries.map((entry) => ({ id: entry.id, isActive: entry.isActive })),
          testingPeriods: seesTutoring
            ? member.testingPeriods
            : member.testingPeriods.map((period) => ({ id: period.id, status: period.status })),
        })),
      });
    } catch (err) {
      logger.error('StaffAPI', 'Error listing staff members:', err);
      return fail(c, err, 'Erreur lors de la récupération des membres staff', 'StaffAPI');
    }
  });

  router.post(`${base}/staff/members`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody<{
        userId: string;
        grade: string;
        userTag?: string;
        username?: string;
        displayName?: string;
        avatarUrl?: string;
        createTestingPeriod?: boolean;
      }>(c);

      if (!body?.userId || !body?.grade) {
        return send(c, { error: 'userId et grade sont obligatoires' }, 400);
      }

      const member = await addStaffMember(
        guildId,
        body.userId,
        String(body.grade),
        body.userTag,
        body.username,
        body.displayName,
        body.avatarUrl,
      );

      if (body.createTestingPeriod !== false) {
        await createTestingPeriod(guildId, body.userId, undefined, undefined, body.grade);
      }

      await pushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Ajout membre staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Nouveau membre staff: ${body.username || body.userId} (${body.grade}) (Tutorat: ${body.createTestingPeriod !== false ? 'OUI' : 'NON'})`,
        channelId: null
      });

      return send(c, { member }, 201);
    } catch (err) {
      logger.error('StaffAPI', 'Error adding staff member:', err);
      return fail(c, err, "Erreur lors de l'ajout du membre staff", 'StaffAPI');
    }
  });

  router.patch(`${base}/staff/members/:userId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const userId = c.req.param('userId');
    const staffUserId = userId;
    try {
      const body = await readBody<{
        grade?: string;
        action?: string;
        reason?: string;
      }>(c);

      if (body?.grade) {
        await updateStaffGrade(guildId, staffUserId, String(body.grade));

        await pushAudit(guildId, {
          user: user.username ?? `User${user.userId}`,
          action: 'Changement de grade staff',
          context: getGuildName(client, guildId),
          module: 'Staff Management',
          eventType: 'Manuel',
          details: `Grade changé pour ${staffUserId}: ${body.grade}`,
          channelId: null
        });
      }

      if (body?.action === 'suspend' || body?.action === 'unsuspend') {
        const suspended = body.action === 'suspend';
        await setStaffSuspension(guildId, staffUserId, suspended, {
          reason: body?.reason ?? null,
          actorUserId: user.userId,
        });

        await pushAudit(guildId, {
          user: user.username ?? `User${user.userId}`,
          action: suspended ? 'Suspension membre staff' : 'Réintégration membre staff',
          context: getGuildName(client, guildId),
          module: 'Staff Management',
          eventType: 'Manuel',
          details: suspended
            ? `Membre staff suspendu: ${staffUserId}${body?.reason ? ` (Raison: ${body.reason})` : ''}`
            : `Suspension levée pour: ${staffUserId}`,
          channelId: null
        });
      }

      if (body?.action === 'remove') {
        await removeStaffMember(guildId, staffUserId);

        await pushAudit(guildId, {
          user: user.username ?? `User${user.userId}`,
          action: 'Retrait member staff',
          context: getGuildName(client, guildId),
          module: 'Staff Management',
          eventType: 'Manuel',
          details: `Membre staff retiré: ${staffUserId}`,
          channelId: null
        });
      }

      return send(c, { ok: true });
    } catch (err) {
      logger.error('StaffAPI', 'Error updating staff member:', err);
      return fail(c, err, 'Erreur lors de la mise à jour du membre staff', 'StaffAPI');
    }
  });

  router.post(`${base}/staff/:staffUserId{[0-9]+}/notes`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
        const staffUserId = c.req.param('staffUserId');
        try {
          const body = await readBody<{ content: string; title?: string; category?: string; warningId?: string }>(c);

          if (!body?.content) {
            return send(c, { error: 'Le contenu de la note est requis' }, 400);
          }
          const note = await createManagerNote(guildId, staffUserId, user.userId, body.content.slice(0, 4000), {
            title: body.title,
            category: body.category,
            warningId: body.warningId,
          });

          await pushAudit(guildId, {
            user: user.username ?? `User${user.userId}`,
            action: 'Ajout note manager',
            context: getGuildName(client, guildId),
            module: 'Staff Management',
            eventType: 'Manuel',
            details: `Note ajoutée pour le membre ${staffUserId}`,
            channelId: null
          });

          return send(c, { note }, 201);
        } catch (err) {
          logger.error('StaffAPI', 'Error creating manager note:', err);
          return fail(c, err, 'Erreur lors de la création de la note', 'StaffAPI');
        }
  });

  router.post(`${base}/staff/warnings`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody<{
        staffUserId: string;
        reason: string;
        expiresAt?: string;
      }>(c);

      if (!body?.staffUserId || !body?.reason) {
        return send(c, { error: 'staffUserId et reason sont obligatoires' }, 400);
      }

      const warning = await issueStaffWarning(
        guildId,
        body.staffUserId,
        user.userId,
        body.reason,
        body.expiresAt ? new Date(body.expiresAt) : undefined
      );

      await pushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Avertissement staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Avertissement généré: ${body.reason}`,
        channelId: null
      });

      return send(c, { warning }, 201);
    } catch (err) {
      logger.error('StaffAPI', 'Error issuing warning:', err);
      return fail(c, err, "Erreur lors de la génération de l'avertissement", 'StaffAPI');
    }
  });

  router.post(`${base}/staff/blacklist`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody<{
        staffUserId: string;
        reason: string;
        endDate?: string;
      }>(c);

      if (!body?.staffUserId || !body?.reason) {
        return send(c, { error: 'staffUserId et reason sont obligatoires' }, 400);
      }

      const blacklist = await blacklistStaff(
        guildId,
        body.staffUserId,
        user.userId,
        body.reason,
        body.endDate ? new Date(body.endDate) : undefined
      );

      await pushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Blacklist staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Blacklist appliquée: ${body.reason}`,
        channelId: null
      });

      return send(c, { blacklist }, 201);
    } catch (err) {
      logger.error('StaffAPI', 'Error blacklisting staff:', err);
      return fail(c, err, 'Erreur lors de la blacklist', 'StaffAPI');
    }
  });

  router.get(`${base}/staff/roles`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const roles = await getStaffRoles(guildId);
      return send(c, { roles });
    } catch (err) {
      logger.error('StaffAPI', 'Error getting staff roles:', err);
      return fail(c, err, 'Erreur lors de la récupération des rôles staff', 'StaffAPI');
    }
  });

  router.post(`${base}/staff/hierarchies`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody<{
        name: string;
        description?: string;
        color?: string;
        icon?: string;
        discordRoleId?: string;
        poleRoleId?: string | null;
        createPoleRole?: boolean;
        responsableUserId?: string;
        parentHierarchyId?: string | null;
        separatorRoleId?: string | null;
        separatorStyle?: string | null;
        isStaff?: boolean;
      }>(c);

      if (!body?.name) {
        return send(c, { error: 'name est obligatoire' }, 400);
      }

      let hierarchy = await createStaffHierarchy(
        guildId,
        body.name,
        body.description,
        body.color,
        body.icon,
        body.discordRoleId,
        body.responsableUserId,
        body.parentHierarchyId,
        body.poleRoleId,
        body.createPoleRole,
        body.isStaff
      );

      let separators: Awaited<ReturnType<typeof applyStaffSeparators>> | undefined;
      let separatorError: string | undefined;
      if (body.separatorStyle || body.separatorRoleId) {
        hierarchy = (await updateStaffHierarchy(guildId, hierarchy.id, {
          separatorStyle: body.separatorStyle ?? null,
          separatorRoleId: body.separatorRoleId ?? null,
        })) ?? hierarchy;
        ({ separators, separatorError } = await runSeparators(guildId));
      }

      void safePushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Création hiérarchie staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Hiérarchie créée: ${body.name}`,
        channelId: null
      }, 'staff hierarchy creation');

      return send(c, { hierarchy, separators, separatorError }, 201);
    } catch (err) {
      logger.error('StaffAPI', 'Error creating staff hierarchy:', err);
      return send(c, { error: publicErrorMessage(err, 'Erreur lors de la création de la hiérarchie staff') }, err instanceof Error && /Hiérarchie/i.test(err.message)
        ? 400
        : 500);
    }
  });

  router.patch(`${base}/staff/hierarchies/:id`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const id = c.req.param('id');
    const hierarchyId = id;
    try {
      const body = await readBody<{
        name?: string;
        description?: string | null;
        color?: string | null;
        icon?: string | null;
        discordRoleId?: string | null;
        poleRoleId?: string | null;
        createPoleRole?: boolean;
        separatorRoleId?: string | null;
        separatorStyle?: string | null;
        responsableUserId?: string | null;
        parentHierarchyId?: string | null;
        isStaff?: boolean;
        enabled?: boolean;
        sortOrder?: number;
      }>(c);

      if (body && body.isStaff !== undefined && typeof body.isStaff !== 'boolean') {
        return send(c, { error: 'isStaff doit être un booléen' }, 400);
      }

      const updated = await updateStaffHierarchy(guildId, hierarchyId, body ?? {});
      if (!updated) {
        return send(c, { error: 'Hiérarchie introuvable' }, 404);
      }

      // Nom, grades, rôle de pôle ou séparateur changés : le rôle Discord doit suivre.
      const { separators, separatorError } = body && ('separatorStyle' in body || 'separatorRoleId' in body || 'poleRoleId' in body || 'createPoleRole' in body || 'name' in body)
        ? await runSeparators(guildId)
        : { separators: undefined, separatorError: undefined };

      void safePushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Modification hiérarchie staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Hiérarchie modifiée: ${updated.name}`,
        channelId: null
      }, 'staff hierarchy update');

      return send(c, { hierarchy: updated, separators, separatorError });
    } catch (err) {
      logger.error('StaffAPI', 'Error updating staff hierarchy:', err);
      const errorMessage = describeUnknownError(err);
      return send(c, { error: errorMessage }, /Hiérarchie/i.test(errorMessage)
        ? 400
        : 500);
    }
  });

  router.delete(`${base}/staff/hierarchies/:id`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const id = c.req.param('id');
    const hierarchyId = id;
    try {
      const deleted = await deleteStaffHierarchy(guildId, hierarchyId);
      if (!deleted) {
        return send(c, { error: 'Hiérarchie introuvable' }, 404);
      }

      void safePushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Suppression hiérarchie staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Hiérarchie supprimée: ${deleted.name}`,
        channelId: null
      }, 'staff hierarchy deletion');

      return send(c, { ok: true });
    } catch (err) {
      logger.error('StaffAPI', 'Error deleting staff hierarchy:', err);
      return fail(c, err, 'Erreur lors de la suppression de la hiérarchie staff', 'StaffAPI');
    }
  });

  router.post(`${base}/staff/hierarchies/:id/import-roles`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const id = c.req.param('id');
    const hierarchyId = id;
    try {
      const body = await readBody<{
        discordRoleId: string;
        grade: string;
      }>(c);

      if (!body?.discordRoleId || !body?.grade) {
        return send(c, { error: 'discordRoleId et grade sont obligatoires' }, 400);
      }

      const result = await importRoleMembers(guildId, hierarchyId, body.discordRoleId, body.grade);
      return send(c, result);
    } catch (err: unknown) {
      logger.error('StaffAPI', 'Error importing role members:', err);
      return send(c, { error: publicErrorMessage(err, "Erreur lors de l'import") }, 500);
    }
  });

  router.post(`${base}/staff/members/:userId/hierarchy-grade`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const userId = c.req.param('userId');
    try {
      const body = await readBody<{
        hierarchyId?: string | null;
        grade?: string | null;
      }>(c);

      const result = await addMemberToHierarchy(guildId, userId, body?.hierarchyId ?? null, body?.grade ?? null);
      return send(c, { ok: true, grade: result });
    } catch (err: unknown) {
      logger.error('StaffAPI', 'Error adding member to hierarchy:', err);
      return send(c, { error: publicErrorMessage(err, "Erreur lors de l'ajout") }, /détecter automatiquement/i.test(errorMessage(err))
        ? 400
        : 500);
    }
  });

  router.delete(`${base}/staff/members/:userId/hierarchy-grade/:hierarchyId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const userId = c.req.param('userId');
    const hierarchyId = c.req.param('hierarchyId');
    try {
      await removeMemberFromHierarchy(guildId, userId, hierarchyId);
      return send(c, { ok: true });
    } catch (err: unknown) {
      logger.error('StaffAPI', 'Error removing member from hierarchy:', err);
      return send(c, { error: publicErrorMessage(err, 'Erreur lors du retrait') }, 500);
    }
  });

  router.post(`${base}/staff/polls`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody<{
        title: string;
        description?: string;
        options: string[];
        closesAt?: string;
        isAnonymous?: boolean;
      }>(c);

      if (!body?.title || !Array.isArray(body?.options) || body.options.length < 2) {
        return send(c, { error: 'title et au moins 2 options sont obligatoires' }, 400);
      }

      const author = await getStaffMember(guildId, user.userId);
      if (!author) {
        return send(c, { error: 'Le créateur doit être membre du staff' }, 403);
      }

      const poll = await createPoll(
        guildId,
        author.id,
        body.title.trim(),
        body.description?.trim() || '',
        body.options.map((opt) => opt.trim()).filter(Boolean),
        body.isAnonymous ?? true,
        body.closesAt ? new Date(body.closesAt) : undefined
      );

      await pushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: 'Création sondage staff',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Sondage créé: ${poll.title}`,
        channelId: null
      });

      return send(c, { poll }, 201);
    } catch (err) {
      logger.error('StaffAPI', 'Error creating poll:', err);
      return fail(c, err, 'Erreur lors de la création du sondage', 'StaffAPI');
    }
  });

  router.post(`${base}/staff/resignations`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody<{ reason: string }>(c);

      if (!body?.reason?.trim()) {
        return send(c, { error: 'Le motif est obligatoire' }, 400);
      }

      const staffMember = await prisma.staffMember.findFirst({
        where: { guildId, userId: user.userId }
      });

      if (!staffMember) {
        return send(c, { error: 'Vous ne faites pas partie du staff' }, 403);
      }

      const existingPending = await prisma.staffResignation.findFirst({
        where: { guildId, staffUserId: staffMember.id, status: 'PENDING' }
      });

      if (existingPending) {
        return send(c, { error: 'Une demande de démission est déjà en cours', resignation: existingPending }, 409);
      }

      const reason = body.reason.trim().slice(0, 500);
      const resignation = await prisma.staffResignation.create({
        data: {
          guildId,
          staffUserId: staffMember.id,
          reason,
          status: 'PENDING'
        }
      });

      const managers = await prisma.staffMember.findMany({
        where: {
          guildId,
          grade: { in: ['Manager', 'Admin', 'Administrateur', 'Fondateur', 'Direction'] }
        }
      });

      if (managers.length > 0) {
        await notifyMany(managers.map((m) => m.userId), {
          guildId,
          kind: 'staff.resignation_requested',
          title: 'Demande de démission',
          message: `**${staffMember.username ?? user.userId}** a soumis une demande de démission via le dashboard.\n\n**Motif :**\n> ${reason}`,
          severity: 'WARNING',
          link: '/staff-management?tab=resignations',
          actorId: user.userId,
          data: { resignationId: resignation.id },
        });
      }

      return send(c, { resignation }, 201);
    } catch (err) {
      logger.error('ResignationsAPI', 'Error creating resignation:', err);
      return fail(c, err, 'Erreur lors de la soumission', 'ResignationsAPI');
    }
  });

  router.patch(`${base}/staff/resignations/:resignationId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    if (access.level !== 'admin') {
      return send(c, { error: 'Accès refusé' }, 403);
    }
    const resignationId = c.req.param('resignationId');
    try {
      const body = await readBody<{ action: 'APPROVED' | 'REJECTED'; note?: string }>(c);

      if (!body?.action || !['APPROVED', 'REJECTED'].includes(body.action)) {
        return send(c, { error: 'action doit être APPROVED ou REJECTED' }, 400);
      }

      const resignation = await prisma.staffResignation.findFirst({
        where: { id: resignationId, guildId },
        include: { staffMember: { select: { userId: true, username: true, displayName: true } } }
      });

      if (!resignation) {
        return send(c, { error: 'Demande introuvable' }, 404);
      }

      if (resignation.status !== 'PENDING') {
        return send(c, { error: 'Cette demande a déjà été traitée' }, 409);
      }

      const updated = await prisma.staffResignation.update({
        where: { id: resignationId },
        data: {
          status: body.action,
          decisionByUserId: user.userId,
          decisionNote: body.note ?? null,
          decidedAt: new Date()
        }
      });

      await notify({
        guildId,
        userId: resignation.staffMember.userId,
        kind: 'staff.resignation_decided',
        title: body.action === 'APPROVED' ? 'Démission approuvée' : 'Démission refusée',
        message: body.action === 'APPROVED'
          ? `Votre demande de démission a été **approuvée** par la direction.${body.note ? `\n\n📝 **Note :** ${body.note}` : ''}`
          : `Votre demande de démission a été **refusée** par la direction.${body.note ? `\n\n📝 **Motif :** ${body.note}` : ''}`,
        severity: body.action === 'APPROVED' ? 'SUCCESS' : 'ERROR',
        link: '/profile',
        actorId: user.userId,
      }).catch(() => null);

      await pushAudit(guildId, {
        user: user.username ?? `User${user.userId}`,
        action: `Démission ${body.action === 'APPROVED' ? 'approuvée' : 'refusée'}`,
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Résignation ${resignationId} de ${resignation.staffMember.username ?? resignation.staffMember.userId} → ${body.action}${body.note ? ` (${body.note})` : ''}`,
        channelId: null
      });

      return send(c, { resignation: updated });
    } catch (err) {
      logger.error('ResignationsAPI', 'Error updating resignation:', err);
      return fail(c, err, 'Erreur lors du traitement de la demande', 'ResignationsAPI');
    }
  });

  router.post(`${base}/staff/resignations/:resignationId/ticket`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    if (access.level !== 'admin') {
      return send(c, { error: 'Accès refusé' }, 403);
    }
    const resignationId = c.req.param('resignationId');
    try {
      const resignation = await prisma.staffResignation.findFirst({
        where: { id: resignationId, guildId },
        include: { staffMember: { select: { userId: true, username: true, displayName: true } } }
      });

      if (!resignation) {
        return send(c, { error: 'Demande introuvable' }, 404);
      }

      if (resignation.status !== 'PENDING') {
        return send(c, { error: "Impossible d'ouvrir un ticket : la demande est déjà traitée" }, 409);
      }

      if (resignation.ticketChannelId) {
        return send(c, { error: 'Un ticket est déjà ouvert pour cette demande', ticketChannelId: resignation.ticketChannelId }, 409);
      }

      const guildConfig = await prisma.guild.findUnique({
        where: { id: guildId },
        select: { ticketCategoryId: true, ticketStaffRoleId: true }
      });

      const discordGuild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
      if (!discordGuild) {
        return send(c, { error: 'Serveur Discord non disponible' }, 503);
      }

      const targetDiscordUser = await client.users.fetch(resignation.staffMember.userId).catch(() => null);
      const staffName = resignation.staffMember.displayName ?? resignation.staffMember.username ?? resignation.staffMember.userId;
      const channelName = `demission-${staffName.toLowerCase().replace(/[^a-z0-9]/g, '-').slice(0, 30)}`;

      const permissionOverwrites: OverwriteResolvable[] = [
        {
          id: discordGuild.id,
          deny: [PermissionFlagsBits.ViewChannel]
        }
      ];

      if (guildConfig?.ticketStaffRoleId) {
        permissionOverwrites.push({
          id: guildConfig.ticketStaffRoleId,
          allow: [PermissionFlagsBits.ViewChannel, PermissionFlagsBits.SendMessages, PermissionFlagsBits.ReadMessageHistory]
        });
      }

      if (targetDiscordUser) {
        permissionOverwrites.push({
          id: targetDiscordUser.id,
          allow: [PermissionFlagsBits.ViewChannel, PermissionFlagsBits.SendMessages, PermissionFlagsBits.ReadMessageHistory]
        });
      }

      const ticketChannel = await discordGuild.channels.create({
        name: channelName,
        type: ChannelType.GuildText,
        parent: guildConfig?.ticketCategoryId ?? undefined,
        permissionOverwrites,
        reason: `Discussion de démission pour ${staffName}`
      }).catch(() => null);

      if (!ticketChannel) {
        return send(c, { error: 'Impossible de créer le salon Discord' }, 500);
      }

      if (ticketChannel instanceof TextChannel) {
        const introEmbed = new EmbedBuilder()
          .setTitle('📝 Discussion - Demande de démission')
          .setDescription(
            `Ce salon a été créé pour discuter de la demande de démission de **${staffName}**.\n\n` +
            `**Motif fourni :**\n> ${resignation.reason}\n\n` +
            `Merci d'utiliser ce canal pour toute discussion avant de prendre une décision finale.`
          )
          .setColor(COLORS.info)
          .setTimestamp()
          .setFooter({ text: `Référence : ${resignation.id}` });

        await ticketChannel.send({ content: targetDiscordUser ? `<@${targetDiscordUser.id}>` : '', embeds: [introEmbed] }).catch(() => null);
      }

      await prisma.staffResignation.update({
        where: { id: resignationId },
        data: { ticketChannelId: ticketChannel.id }
      });

      return send(c, { ticketChannelId: ticketChannel.id, channelName: ticketChannel.name }, 201);
    } catch (err) {
      logger.error('ResignationsAPI', 'Error creating resignation ticket:', err);
      return fail(c, err, 'Erreur lors de la création du ticket', 'ResignationsAPI');
    }
  });

  return router;
}

