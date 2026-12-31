import {
  errorMessage,
} from '../../utils/errors.js';
import {
  type OverwriteResolvable,
  Client,
  ChannelType,
} from 'discord.js';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { announceTaskCompletion } from './staffTaskCompletion.js';
import { broadcastDashboardStateChange } from '../../api/shared/sharding.js';
import { notify, notifyMany } from '../notifications/notifyService.js';

import { getClient } from '../../utils/client.js';
import {
  formatGuildDateTime,
} from '../../utils/timezone.js';
import { UserFacingError } from '../../utils/userFacingError.js';
import { syncDoingListItemFromTask } from './doingListTaskSync.js';
import * as m from '../../lib/paraglide/messages.js';
import {
  resolveGuildLocale,
  type BotLocale,
} from '../../utils/i18n.js';

import { fetchGuildChannel } from '../../utils/panelMessage.js';
/** Langue des messages d'équipe d'un serveur (notifications, annonces, raisons d'audit). */
const staffLocale = (guildId: string, client?: Client): Promise<BotLocale> => {
  let discord = client;
  try {
    discord ??= getClient();
  } catch {
    // Client pas encore prêt : la langue enregistrée du serveur suffit.
  }
  return resolveGuildLocale(guildId, discord?.guilds?.cache.get(guildId)?.preferredLocale);
};

export const getAbsences = async (guildId: string) => {
  const absences = await prisma.staffAbsence.findMany({
    where: { guildId },
    include: { staffMember: true },
    orderBy: { startDate: 'desc' },
  });

  // Fetch unique superior IDs (Discord IDs)
  const superiorUserIds = [...new Set(absences.map(a => a.superiorUserId).filter(Boolean))] as string[];

  // Pas de requête sans supérieur, mais la forme de la réponse reste la même.
  const superiors = superiorUserIds.length === 0 ? [] : await prisma.staffMember.findMany({
    where: {
      guildId,
      userId: { in: superiorUserIds }
    }
  });

  // Attach superior info and resolve display names
  return absences.map((absence) => {
    const staff = absence.staffMember;
    const superior = absence.superiorUserId ? superiors.find(s => s.userId === absence.superiorUserId) : null;

    // Helper to resolve display name: Pseudo > Tag > Username > Discord ID
    const resolveName = (m: Record<string, unknown> | null | undefined, defaultId: string) => {
      if (!m) return defaultId;
      return m.displayName || m.userTag || m.username || m.userId || defaultId;
    };

    return {
      ...absence,
      staffMember: {
        ...staff,
        displayName: resolveName(staff, absence.staffUserId),
      },
      superior: superior
        ? {
            ...superior,
            displayName: resolveName(superior, absence.superiorUserId!),
          }
        : null,
    };
  });
};

export const getMeetings = async (guildId: string) => {
  return prisma.staffMeeting.findMany({
    where: { guildId },
    include: { presences: { include: { staffMember: { select: { username: true, displayName: true, avatarUrl: true, userId: true } } } } },
    orderBy: { scheduledAt: 'desc' },
  });
};

export const MANAGER_NOTE_CATEGORIES = ['NOTE', 'PRAISE', 'WARNING', 'FOLLOWUP'];

/** Les appelants connaissent l'identifiant Discord ; la table attend celui de la fiche staff. */
const staffIdOf = async (guildId: string, userId: string) => {
  const member = await prisma.staffMember.findUnique({ where: { guildId_userId: { guildId, userId } }, select: { id: true } });
  if (!member) throw new UserFacingError('Membre du staff introuvable');
  return member.id;
};

export const createManagerNote = async (
  guildId: string,
  targetDiscordId: string,
  authorDiscordId: string,
  content: string,
  report: { title?: string; category?: string; warningId?: string } = {}
) => {
  const staffUserId = await staffIdOf(guildId, targetDiscordId);
  const authorUserId = await staffIdOf(guildId, authorDiscordId);
  const category = report.category ?? 'NOTE';
  if (!MANAGER_NOTE_CATEGORIES.includes(category)) throw new UserFacingError('Catégorie de rapport invalide.');
  if (report.warningId) {
    const warning = await prisma.staffWarning.findFirst({ where: { id: report.warningId, guildId, staffUserId }, select: { id: true } });
    if (!warning) throw new UserFacingError('Avertissement introuvable pour ce membre.');
  }

  const note = await prisma.staffManagerNote.create({
    data: {
      guildId,
      staffUserId,
      authorUserId,
      content,
      category,
      title: report.title?.trim().slice(0, 120) || null,
      warningId: report.warningId ?? null,
    }
  });

  // Notifier le staff concerné
  const author = await prisma.staffMember.findUnique({ where: { id: authorUserId } });
  const target = await prisma.staffMember.findUnique({ where: { id: staffUserId } });

  const locale = await staffLocale(guildId);

  // Les rapports structurés sont aussi copiés sur le serveur staff lié ; une simple note reste privée.
  const client = getClient();
  if (client && (category !== 'NOTE' || note.title)) {
    const { mirrorInternalReportToStaffServer } = await import('./staffServerService.js');
    await mirrorInternalReportToStaffServer(client, guildId, {
      title: note.title,
      category,
      content,
      targetName: target?.displayName || target?.username || staffUserId,
      authorName: author?.displayName || author?.username || m.y6_staff_a_manager({}, { locale }),
    }).catch((err) => logger.warn('StaffReport', 'Miroir du rapport interne impossible', err));
  }

  if (target) {
    await notify({
      guildId,
      userId: target.userId,
      kind: 'staff.manager_note',
      title: m.y6_staff_note_title({}, { locale }),
      message: m.y6_staff_note_message({ author: author?.displayName || m.y6_staff_a_manager_lower({}, { locale }) }, { locale }),
      link: `/profile/${target.userId}`,
      actorId: author?.userId,
    }).catch(() => null);
  }

  return note;
};

// Les écritures par identifiant portent aussi le serveur : sans lui, le staff (ou une clé
// MCP) d'un autre serveur supprimait ou modifiait l'élément d'ici en connaissant son id.
// Un élément hors serveur lève l'erreur « introuvable » de Prisma, rendue en 404.
export const deleteManagerNote = async (guildId: string, id: string) => {
  return prisma.staffManagerNote.delete({
    where: { id, guildId }
  });
};

export const getPolls = async (guildId: string) => {
  return prisma.staffPoll.findMany({
    where: { guildId },
    include: {
      options: { include: { _count: { select: { votes: true } } } },
      author: { select: { username: true, displayName: true } },
      votes: { select: { staffUserId: true, optionId: true, staffMember: { select: { userId: true } } } }
    },
    orderBy: { createdAt: 'desc' },
  });
};

export const createPoll = async (
  guildId: string,
  authorUserId: string,
  title: string,
  description: string,
  options: string[],
  isAnonymous: boolean = true,
  closesAt?: Date
) => {
  const poll = await prisma.staffPoll.create({
    data: {
      guildId,
      authorUserId,
      title,
      description,
      isAnonymous,
      closesAt,
    }
  });

  if (options.length > 0) {
    await prisma.staffPollOption.createMany({
      data: options.map((opt, index) => ({
        pollId: poll.id,
        text: opt,
        sortOrder: index
      }))
    });
  }

  // Notifier tout le staff
  const staff = await prisma.staffMember.findMany({
    where: { guildId }
  });

  const locale = await staffLocale(guildId);
  await notifyMany(staff.map(s => s.userId), {
    guildId,
    kind: 'staff.poll_created',
    title: m.y6_staff_poll_title({}, { locale }),
    message: m.y6_staff_poll_message({ title }, { locale }),
    link: '/staff-management/polls',
    data: { pollId: poll.id },
  });

  return poll;
};

export const castPollVote = async (
  guildId: string,
  pollId: string,
  staffUserId: string,
  optionId: string
) => {
  // Le sondage doit être de ce serveur et ouvert, et l'option doit lui appartenir : le
  // dashboard le vérifiait déjà, l'outil MCP non.
  const poll = await prisma.staffPoll.findFirst({
    where: { id: pollId, guildId },
    select: { status: true, closesAt: true, options: { select: { id: true } } },
  });
  if (!poll) throw new Error('Sondage introuvable.');
  if (poll.status !== 'OPEN' || (poll.closesAt && poll.closesAt.getTime() <= Date.now())) {
    throw new Error('Ce sondage est clos.');
  }
  if (!poll.options.some((option) => option.id === optionId)) throw new Error('Option introuvable.');

  return prisma.staffPollVote.upsert({
    where: { pollId_staffUserId: { pollId, staffUserId } },
    update: {
      optionId
    },
    create: {
      pollId,
      optionId,
      staffUserId,
    }
  });
};

export const getProcedures = async (guildId: string) => {
  return prisma.staffProcedure.findMany({
    where: { guildId },
    include: { reads: { select: { staffUserId: true, readAt: true } } },
    orderBy: { sortOrder: 'asc' },
  });
};

export const upsertProcedure = async (
  guildId: string,
  id: string | null,
  title: string,
  content: string,
  sortOrder: number
) => {
  if (id) {
    return prisma.staffProcedure.update({
      where: { id, guildId },
      data: { title, content, sortOrder }
    });
  } else {
    const procedure = await prisma.staffProcedure.create({
      data: { guildId, title, content, sortOrder }
    });

    // Notifier tout le staff (dashboard seulement, comme avant la refonte)
    const staff = await prisma.staffMember.findMany({ where: { guildId }, select: { userId: true } });
    const locale = await staffLocale(guildId);
    await notifyMany(staff.map(s => s.userId), {
      guildId,
      kind: 'staff.procedure_published',
      title: m.y6_staff_procedure_title({}, { locale }),
      message: m.y6_staff_procedure_message({ title }, { locale }),
      link: '/procedures',
      dm: false,
    });

    return procedure;
  }
};

export const deleteProcedure = async (guildId: string, id: string) => {
  return prisma.staffProcedure.delete({
    where: { id, guildId }
  });
};

export const markProcedureAsRead = async (
  procedureId: string,
  staffUserId: string
) => {
  return prisma.staffProcedureRead.upsert({
    where: { procedureId_staffUserId: { procedureId, staffUserId } },
    update: { readAt: new Date() },
    create: { procedureId, staffUserId }
  });
};

export const getStaffAlertsAndProgression = async (guildId: string) => {
  const staff = await prisma.staffMember.findMany({
    where: { guildId },
    include: {
      activities: {
        where: {
          activityDate: { gte: new Date(Date.now() - 30 * 24 * 60 * 60 * 1000) }
        }
      },
      warnings: {
        where: { isActive: true }
      },
      // Les rapports écrits sur la personne, pas ceux qu'elle rédige comme tuteur.
      testingPeriods: { select: { reports: { select: { type: true } } } }
    }
  });

  return staff.map(member => {
    let progressionScore = 100;
    
    progressionScore -= member.warnings.length * 20;

    const reports = member.testingPeriods.flatMap(period => period.reports);
    const positiveReports = reports.filter(r => r.type === 'POSITIVE').length;
    const negativeReports = reports.filter(r => r.type === 'NEGATIVE').length;
    progressionScore += positiveReports * 10;
    progressionScore -= negativeReports * 15;

    let hasInactivityAlert = false;
    const now = new Date();
    const sevenDaysAgo = new Date(now.getTime() - 7 * 24 * 60 * 60 * 1000);
    
    const messages30d = member.activities.reduce((sum, a) => sum + a.messageCount, 0);
    const messages7d = member.activities.filter(a => a.activityDate >= sevenDaysAgo).reduce((sum, a) => sum + a.messageCount, 0);
    
    const avg30d = messages30d / 30;
    const avg7d = messages7d / 7;

    if (avg30d > 2 && avg7d < avg30d * 0.5) {
      hasInactivityAlert = true;
    }

    return {
      staffUserId: member.userId,
      progressionScore: Math.max(0, progressionScore),
      hasInactivityAlert,
      avg30d: Math.round(avg30d * 10) / 10,
      avg7d: Math.round(avg7d * 10) / 10
    };
  });
};

export const getNotifications = async (guildId: string, userId: string) => {
  return prisma.notification.findMany({
    // Même boîte que le dashboard : sans les archivées, une notification regroupée remonte à sa dernière mise à jour.
    where: { guildId, userId, archivedAt: null },
    orderBy: { updatedAt: 'desc' },
    take: 50
  });
};

export const markNotificationRead = async (id: string, userId: string) => {
  return prisma.notification.update({
    where: { id, userId },
    data: { isRead: true }
  });
};

export const markAllNotificationsRead = async (guildId: string, userId: string) => {
  const result = await prisma.notification.updateMany({
    where: { guildId, userId, isRead: false },
    data: { isRead: true }
  });
  broadcastDashboardStateChange(guildId, 'notifications_updated');
  return result;
};

/**
 * Récupère les données du calendrier pour le staff (absences + vocal)
 */
export const getStaffCalendarData = async (guildId: string, start: Date, end: Date, staffUserIds?: string[]) => {
  let absences: Record<string, unknown>[] = [];
  let voiceSessions: Record<string, unknown>[] = [];

  try {
    absences = await prisma.staffAbsence.findMany({
      where: {
        guildId,
        status: { in: ['APPROVED', 'ACKNOWLEDGED', 'PENDING'] },
        startDate: { lte: end },
        OR: [
          { endDate: { gte: start } },
          { isIndefinite: true }
        ],
        staffMember: {
          blacklistEntries: {
            none: {
              isActive: true
            }
          }
        },
        ...(staffUserIds ? { staffUserId: { in: staffUserIds } } : {})
      },
      include: { staffMember: true }
    });
  } catch (err: unknown) {
    logger.error('StaffLeadership', `Error fetching absences: ${errorMessage(err)}`);
  }

  try {
    voiceSessions = await prisma.staffVoiceSession.findMany({
      where: {
        guildId,
        joinedAt: { gte: start, lte: end },
        staffMember: {
          blacklistEntries: {
            none: {
              isActive: true
            }
          }
        },
        ...(staffUserIds ? { staffUserId: { in: staffUserIds } } : {})
      },
      include: { staffMember: true }
    });
  } catch (err: unknown) {
    logger.error('StaffLeadership', `Error fetching voice sessions: ${errorMessage(err)}`);
  }

  let meetings: Record<string, unknown>[] = [];
  try {
    meetings = await prisma.staffMeeting.findMany({
      where: {
        guildId,
        scheduledAt: { gte: start, lte: end }
      },
      include: {
        reminders: true,
        presences: {
          where: {
            staffMember: {
              blacklistEntries: {
                none: {
                  isActive: true
                }
              }
            }
          },
          include: {
            staffMember: true
          }
        }
      }
    });
  } catch (err: unknown) {
    logger.error('StaffLeadership', `Error fetching meetings: ${(err as Error).message}`);
  }

  let calls: Record<string, unknown>[] = [];
  try {
    calls = await prisma.staffCall.findMany({
      where: {
        guildId,
        scheduledAt: { gte: start, lte: end }
      },
      include: {
        creator: true,
        reminders: true,
        invitees: {
          include: {
            staffMember: true
          }
        }
      }
    });
  } catch (err: unknown) {
    logger.error('StaffLeadership', `Error fetching calls: ${(err as Error).message}`);
  }

  let tasks: Record<string, unknown>[] = [];
  try {
    tasks = await prisma.staffTask.findMany({
      where: {
        guildId,
        OR: [
          { dueDate: { gte: start, lte: end } },
          { dueDate: null }
        ],
        assignee: {
          blacklistEntries: {
            none: {
              isActive: true
            }
          }
        },
        ...(staffUserIds ? { assignee: { id: { in: staffUserIds } } } : {})
      },
      include: {
        assignee: true,
        creator: true,
        reminders: true
      }
    });
  } catch (err: unknown) {
    logger.error('StaffLeadership', `Error fetching tasks: ${errorMessage(err)}`);
  }

  return { absences, voiceSessions, meetings, calls, tasks };
};

// ==========================================
// CALLS SERVICES
// ==========================================

export const getCalls = async (guildId: string) => {
  return prisma.staffCall.findMany({
    where: { guildId },
    include: {
      creator: true,
      invitees: { include: { staffMember: true } }
    },
    orderBy: { scheduledAt: 'desc' }
  });
};

async function resolveInviteeCUIDs(client: Client, guildId: string, ids: string[]): Promise<string[]> {
  const cuids: string[] = [];

  for (const idOrUserId of ids) {
    if (!idOrUserId) continue;

    // 1. Check if it's already a valid CUID for an existing StaffMember in this guild
    let member = await prisma.staffMember.findFirst({
      where: {
        id: idOrUserId,
        guildId
      }
    });

    if (!member) {
      // 2. Check if it's a Discord userId for an existing StaffMember in this guild
      member = await prisma.staffMember.findFirst({
        where: {
          userId: idOrUserId,
          guildId
        }
      });
    }

    if (!member) {
      // 3. Create a new StaffMember record
      let username: string | null = null;
      let displayName: string | null = null;
      let avatarUrl: string | null = null;
      try {
        const discordGuild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
        if (discordGuild) {
          const memberObj = await discordGuild.members.fetch(idOrUserId).catch(() => null);
          if (memberObj) {
            username = memberObj.user.username;
            displayName = memberObj.displayName || memberObj.user.globalName || username;
            avatarUrl = memberObj.user.displayAvatarURL() || '';
          } else {
            const userObj = await client.users.fetch(idOrUserId).catch(() => null);
            if (userObj) {
              username = userObj.username;
              displayName = userObj.globalName || username;
              avatarUrl = userObj.displayAvatarURL() || '';
            }
          }
        }
      } catch (err) {
        logger.error('StaffLeadership', `Erreur lors de la récupération des infos Discord pour le membre invité ${idOrUserId}: ${err}`);
      }

      member = await prisma.staffMember.create({
        data: {
          guildId,
          userId: idOrUserId,
          grade: 'Staff',
          username,
          displayName,
          avatarUrl
        }
      });
    }

    if (member && !cuids.includes(member.id)) {
      cuids.push(member.id);
    }
  }

  return cuids;
}

const callChannelName = (title: string) => `call-${title.toLowerCase().replace(/\s+/g, '-')}`.slice(0, 100);

export const createCall = async (
  client: Client,
  guildId: string,
  createdByUserId: string,
  title: string,
  description: string | null,
  scheduledAt: Date,
  channelMode: string,
  channelType?: string | null,
  discordChannelId?: string | null,
  isTempChannel: boolean = true,
  inviteeUserIds: string[] = [] // StaffMember IDs (CUIDs) or Discord User IDs
) => {
  try {
    const finalInviteeCUIDs = await resolveInviteeCUIDs(client, guildId, inviteeUserIds);

    const creator = await prisma.staffMember.findUnique({
      where: { guildId_userId: { guildId, userId: createdByUserId } }
    });
    if (!creator) throw new Error("Le créateur n'est pas un membre du staff.");

    const discordGuild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
    if (!discordGuild) throw new Error("Impossible d'accéder au serveur Discord.");

    let finalChannelId = discordChannelId;

    if (channelMode === 'CREATE_NEW' && channelType) {
      let categoryId = undefined;
      const voiceConfig = await prisma.guild.findUnique({
        where: { id: guildId },
        select: { meetingVoiceChannelId: true }
      });
      if (voiceConfig?.meetingVoiceChannelId) {
        const configChan = await discordGuild.channels.fetch(voiceConfig.meetingVoiceChannelId).catch(() => null);
        if (configChan) categoryId = configChan.parentId ?? undefined;
      }

      const permissionOverwrites: OverwriteResolvable[] = [
        {
          id: discordGuild.id,
          deny: channelType === 'THREAD' ? [] : ['Connect', 'ViewChannel']
        },
        {
          id: createdByUserId,
          allow: channelType === 'THREAD' 
            ? ['ViewChannel', 'SendMessages'] 
            : ['ViewChannel', 'Connect', 'Speak', 'MuteMembers', 'MoveMembers']
        }
      ];

      const inviteeStaff = await prisma.staffMember.findMany({
        where: { id: { in: finalInviteeCUIDs } }
      });

      for (const invitee of inviteeStaff) {
        permissionOverwrites.push({
          id: invitee.userId,
          allow: channelType === 'THREAD' ? ['ViewChannel', 'SendMessages'] : ['ViewChannel', 'Connect', 'Speak']
        });
      }

      let type = ChannelType.GuildVoice;
      if (channelType === 'STAGE') type = ChannelType.GuildStageVoice;

      const newChannel = await discordGuild.channels.create({
        name: callChannelName(title),
        type,
        parent: categoryId,
        permissionOverwrites,
        reason: m.y6_staff_call_create_reason({ user: createdByUserId }, { locale: await staffLocale(guildId, client) })
      });

      finalChannelId = newChannel.id;
    }

    const validInvitees = await prisma.staffMember.findMany({
      where: { id: { in: finalInviteeCUIDs } },
      select: { id: true }
    });
    const validInviteeIds = validInvitees.map(m => m.id);

    const call = await prisma.staffCall.create({
      data: {
        guildId,
        title,
        description,
        scheduledAt,
        status: 'SCHEDULED',
        creatorId: creator.id,
        channelMode,
        channelType: channelType ?? null,
        discordChannelId: finalChannelId ?? null,
        isTempChannel,
        invitees: {
          create: validInviteeIds.map(id => ({ staffUserId: id }))
        }
      },
      include: {
        creator: true,
        invitees: { include: { staffMember: true } }
      }
    });

    const inviteeStaff = await prisma.staffMember.findMany({
      where: { id: { in: finalInviteeCUIDs } }
    });

    const locale = await staffLocale(guildId, client);
    const timeLabel = await formatGuildDateTime(guildId, scheduledAt, locale);
    await notifyMany(inviteeStaff.map(m => m.userId), {
      guildId,
      kind: 'planning.call_scheduled',
      title: m.y6_staff_call_title({}, { locale }),
      message: m.y6_staff_call_message({ title, time: timeLabel }, { locale }),
      link: '/planning',
    });

    return call;
  } catch (error) {
    logger.error('StaffLeadership', `Erreur lors de la création de l'appel: ${error instanceof Error ? error.message : error}`);
    throw error;
  }
};

export const updateCall = async (
  client: Client,
  guildId: string,
  id: string,
  data: {
    title?: string;
    description?: string | null;
    scheduledAt?: Date;
    endedAt?: Date;
    status?: 'SCHEDULED' | 'ACTIVE' | 'COMPLETED' | 'CANCELED';
    invitees?: string[];
  }
) => {
  const existingCall = await prisma.staffCall.findFirst({
    where: { id, guildId },
    include: { invitees: true }
  });
  if (!existingCall) throw new Error("Appel introuvable.");

  const updatePayload: Record<string, unknown> = {};
  if (data.title) updatePayload.title = data.title;
  if (data.description !== undefined) updatePayload.description = data.description;
  if (data.scheduledAt) updatePayload.scheduledAt = data.scheduledAt;
  // Appel déplacé : il sera de nouveau annoncé à sa nouvelle heure.
  if (data.scheduledAt && data.scheduledAt.getTime() !== existingCall.scheduledAt.getTime()) updatePayload.startNotifiedAt = null;
  if (data.endedAt) updatePayload.endedAt = data.endedAt;
  if (data.status) updatePayload.status = data.status;

  if (data.status === 'COMPLETED' && !existingCall.endedAt) {
    updatePayload.endedAt = new Date();
  }

  if (data.invitees) {
    const resolvedCUIDs = await resolveInviteeCUIDs(client, guildId, data.invitees);
    const validMembers = await prisma.staffMember.findMany({
      where: { id: { in: resolvedCUIDs } },
      select: { id: true }
    });
    await prisma.staffCallInvitee.deleteMany({ where: { callId: id } });
    updatePayload.invitees = {
      create: validMembers.map(m => ({ staffUserId: m.id }))
    };
  }

  const updatedCall = await prisma.staffCall.update({
    where: { id, guildId },
    data: updatePayload,
    include: {
      creator: true,
      invitees: { include: { staffMember: true } }
    }
  });

  // Salon créé pour l'appel : son nom et ses accès suivent le titre et les invités.
  if ((data.title || data.invitees) && updatedCall.channelMode === 'CREATE_NEW' && updatedCall.channelType !== 'THREAD' && updatedCall.discordChannelId) {
    try {
      const channel = await fetchGuildChannel(client, guildId, updatedCall.discordChannelId);
      if (channel && 'permissionOverwrites' in channel) {
        if (data.title && data.title !== existingCall.title) await channel.setName(callChannelName(data.title));
        if (data.invitees) {
          const previous = await prisma.staffMember.findMany({
            where: { id: { in: existingCall.invitees.map(i => i.staffUserId) } },
            select: { userId: true }
          });
          const before = new Set(previous.map(p => p.userId));
          const after = new Set(updatedCall.invitees.map(i => i.staffMember.userId));
          for (const userId of after) {
            if (!before.has(userId)) await channel.permissionOverwrites.edit(userId, { ViewChannel: true, Connect: true, Speak: true });
          }
          for (const userId of before) {
            if (!after.has(userId) && userId !== updatedCall.creator.userId) await channel.permissionOverwrites.delete(userId);
          }
        }
      }
    } catch (err) {
      logger.warn('StaffLeadership', `Salon de l'appel ${id} non synchronisé : ${errorMessage(err)}`);
    }
  }

  if (data.status === 'COMPLETED' && updatedCall.isTempChannel && updatedCall.discordChannelId) {
    const discordGuild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
    if (discordGuild) {
      const channel = await discordGuild.channels.fetch(updatedCall.discordChannelId).catch(() => null);
      if (channel) {
        await channel.delete(m.y6_staff_call_ended_reason({}, { locale: await staffLocale(guildId, client) })).catch(() => null);
      }
    }
  }

  return updatedCall;
};

export const deleteCall = async (client: Client, guildId: string, id: string) => {
  const call = await prisma.staffCall.findFirst({ where: { id, guildId } });
  if (!call) return;

  if (call.discordChannelId && call.isTempChannel && call.channelMode === 'CREATE_NEW') {
    const discordGuild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
    if (discordGuild) {
      const channel = await discordGuild.channels.fetch(call.discordChannelId).catch(() => null);
      if (channel) {
        await channel.delete(m.y6_staff_call_deleted_reason({}, { locale: await staffLocale(guildId, client) })).catch(() => null);
      }
    }
  }

  return prisma.staffCall.delete({ where: { id, guildId } });
};

// ==========================================
// CALL PERMISSIONS
// ==========================================

const DEFAULT_CALL_PERMISSION_CONFIG = {
  mode: 'EVERYONE' as const,
  allowedRoleIds: [] as string[],
  allowedUserIds: [] as string[],
};

export const getCallPermissionConfig = async (guildId: string) => {
  const config = await prisma.callPermissionConfig.findUnique({ where: { guildId } });
  return config ?? { guildId, ...DEFAULT_CALL_PERMISSION_CONFIG };
};

export const updateCallPermissionConfig = async (
  guildId: string,
  data: { mode: 'EVERYONE' | 'RESTRICTED'; allowedRoleIds: string[]; allowedUserIds: string[] }
) => {
  return prisma.callPermissionConfig.upsert({
    where: { guildId },
    update: {
      mode: data.mode,
      allowedRoleIds: data.allowedRoleIds,
      allowedUserIds: data.allowedUserIds,
    },
    create: {
      guildId,
      mode: data.mode,
      allowedRoleIds: data.allowedRoleIds,
      allowedUserIds: data.allowedUserIds,
    },
  });
};

// ==========================================
// TASKS SERVICES
// ==========================================

export const getTasks = async (guildId: string, assigneeId?: string) => {
  return prisma.staffTask.findMany({
    where: {
      guildId,
      ...(assigneeId ? { assigneeId } : {})
    },
    include: {
      assignee: true,
      creator: true
    },
    orderBy: { dueDate: 'asc' }
  });
};

export const createTask = async (
  guildId: string,
  createdByUserId: string,
  title: string,
  description: string | null,
  priority: 'LOW' | 'MEDIUM' | 'HIGH',
  dueDate: Date | null,
  // Vide : la tâche revient à son créateur.
  assigneeStaffId: string | undefined,
  // Une carte de liste de suivi peut être attribuée par un admin hors staff :
  // la tâche est alors créée au nom de la personne attitrée.
  fallbackCreatorStaffId?: string
) => {
  const creator = await prisma.staffMember.findUnique({
    where: { guildId_userId: { guildId, userId: createdByUserId } }
  });
  const creatorId = creator?.id ?? fallbackCreatorStaffId;
  if (!creatorId) throw new Error("Le créateur n'est pas un membre du staff.");

  const assigneeId = assigneeStaffId || creatorId;
  const assignee = await prisma.staffMember.findFirst({ where: { id: assigneeId, guildId }, select: { id: true } });
  if (!assignee) throw new UserFacingError('Membre du staff introuvable');

  const task = await prisma.staffTask.create({
    data: {
      guildId,
      title,
      description,
      priority,
      dueDate,
      assigneeId,
      creatorId,
      status: 'PENDING'
    },
    include: {
      assignee: true,
      creator: true
    }
  });

  if (task.assignee.userId !== createdByUserId) {
    const locale = await staffLocale(guildId);
    await notify({
      guildId,
      userId: task.assignee.userId,
      kind: 'planning.task_assigned',
      title: m.y6_staff_task_title({}, { locale }),
      message: m.y6_staff_task_message({ title, priority }, { locale }),
      link: '/planning',
      actorId: task.creator?.userId,
      data: { taskId: task.id },
    }).catch(() => null);
  }

  return task;
};

export const updateTask = async (
  guildId: string,
  id: string,
  data: {
    title?: string;
    description?: string | null;
    status?: 'PENDING' | 'IN_PROGRESS' | 'COMPLETED';
    priority?: 'LOW' | 'MEDIUM' | 'HIGH';
    dueDate?: Date | null;
    durationMinutes?: number;
    assigneeId?: string;
  }
) => {
  const previous = data.status
    ? await prisma.staffTask.findFirst({ where: { id, guildId }, select: { status: true } })
    : null;
  const task = await prisma.staffTask.update({
    where: { id, guildId },
    data,
    include: {
      assignee: true,
      creator: true
    }
  });
  if (data.status) await announceTaskCompletion(task.id, previous?.status).catch((err) => logger.warn('StaffTasks', 'Fin de tâche non publiée :', err));
  await syncDoingListItemFromTask(task).catch((err) => logger.warn('StaffTasks', 'Carte de liste de suivi non mise à jour :', err));
  return task;
};

export const deleteTask = async (guildId: string, id: string) => {
  return prisma.staffTask.delete({ where: { id, guildId } });
};
