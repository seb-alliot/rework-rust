import { Hono } from 'hono';
import {
  Client,
  DiscordAPIError,
  GuildPremiumTier,
  PermissionFlagsBits,
  type Guild,
} from 'discord.js';
import pLimit from 'p-limit';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { redeemActivationCode } from '../../../utils/activation.js';
import { translate } from '../../../services/integrations/translationService.js';
import { cache } from '../../../utils/cache.js';
import { getGuildLanguageState, normalizeLocale } from '../../../utils/i18n.js';
import { rerenderPersistentPanels } from '../../../services/core/panelRerenderService.js';
import { dashboardAuth, fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import { decodePng } from '../../../services/studio/pngInput.js';
import { getGuildName, resolveAdminAccess, resolveDashboardAccess, getGuildState, HttpError } from '../../shared.js';

/**
 * Limites du dépôt d'emoji, imposées par Discord et non par nous : 256 Ko et
 * des formats d'image que le CDN sait servir. Les rappeler ici évite un
 * aller-retour réseau pour un fichier qui sera refusé de toute façon.
 */
const GUILD_EMOJI_MAX_BYTES = 256 * 1024;
const GUILD_EMOJI_MIME_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];
const GUILD_ROLE_ICON_MIME_TYPES = ['image/png', 'image/jpeg', 'image/webp'];
const GUILD_STICKER_MAX_BYTES = 512 * 1024;

export function createGeneralRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  // Hors serveur : la session suffit, chaque route vérifie elle-même ce qu'elle touche.
  const gate = [dashboardAuth] as const;

  router.post(`/api/dashboard/translate`, ...gate, async (c) => {
    try {
      const body = await readBody<{ text: string; targetLang?: string }>(c);
      if (!body?.text) {
        return send(c, { error: 'Texte à traduire requis' }, 400);
      }
      const translatedText = await translate(body.text, body.targetLang || 'fr');
      return send(c, { translatedText });
    } catch (err) {
      logger.error('GeneralAPI', 'Error translating text:', err);
      return fail(c, err, 'Erreur lors de la traduction', 'GeneralAPI');
    }
  });

  // GET|PATCH /api/dashboard/guilds/:guildId/language
  //
  // Expose la carte « Langue du bot » de l'accueil. `language: null` cote base
  // signifie « detection automatique » : la cascade retombe alors sur la langue
  // declaree du serveur Discord, puis sur l'anglais.
  router.on(['GET', 'PATCH'], `${base}/language`, ...gate, async (c) => {
    const method = c.req.method;
    const user = c.var.dashboardUser;
    const guildId = c.req.param('guildId')!;
    try {
      const access = await resolveDashboardAccess(client, guildId, user.userId);
      if (!access.canViewDashboard) {
        return send(c, { error: 'Accès refusé' }, 403);
      }

      const discordGuild = client.guilds.cache.get(guildId) ?? null;
      const detected = normalizeLocale(discordGuild?.preferredLocale ?? null);

      if (method === 'PATCH') {
        if (!access.canManageSettings) {
          return send(c, { error: 'Accès refusé' }, 403);
        }

        const body = await readBody<{ mode?: 'auto' | 'manual'; language?: string | null }>(c);
        const wantsAuto = body?.mode === 'auto' || body?.language === null;
        const requested = wantsAuto ? null : normalizeLocale(body?.language);

        if (!wantsAuto && !requested) {
          return send(c, { error: "Langue invalide : utilisez 'fr', 'en', ou mode 'auto'" }, 400);
        }

        const before = await getGuildLanguageState(guildId, discordGuild?.preferredLocale ?? null);

        await prisma.guild.upsert({
          where: { id: guildId },
          update: { language: requested },
          create: { id: guildId, language: requested },
        });
        await cache.invalidateGuild(guildId);

        const after = await getGuildLanguageState(guildId, discordGuild?.preferredLocale ?? null);

        // Ecrire la langue ne reecrit pas les messages deja publies : sans ce
        // re-rendu, les panneaux persistants restent dans l'ancienne langue et le
        // reglage passe pour inoperant. C'est ce que fait `/languages rerender`,
        // qui reste utile apres une modification de gabarit.
        const rerender = after.locale === before.locale
          ? null
          : await rerenderPersistentPanels(client, guildId);

        return send(c, {
          mode: after.mode,
          locale: after.locale,
          detected,
          available: ['fr', 'en'],
          rerender: rerender && {
            updated: rerender.updated,
            skipped: rerender.skipped,
            failed: rerender.failed,
          },
        });
      }

      const state = await getGuildLanguageState(guildId, discordGuild?.preferredLocale ?? null);
      return send(c, {
        mode: state.mode,
        locale: state.locale,
        detected,
        available: ['fr', 'en'],
        rerender: null,
      });
    } catch (err) {
      logger.error('GeneralAPI', `Error handling language for guild ${guildId}:`, err);
      return fail(c, err, 'Erreur lors de la gestion de la langue', 'GeneralAPI');
    }
  });

  router.get(`/api/dashboard/guilds`, ...gate, async (c) => {
    const user = c.var.dashboardUser;
    try {
      const guilds = await prisma.guild.findMany({
        orderBy: { updatedAt: 'desc' },
        select: { id: true, updatedAt: true }
      });

      // Cette route est le chemin critique de l'ecran de connexion : elle
      // s'executait en serie alors que `resolveDashboardAccess` fait un
      // `members.fetch()` Discord par serveur. Sur un compte present dans
      // plusieurs dizaines de serveurs, les allers-retours s'additionnaient.
      //
      // La concurrence est bornee pour ne pas envoyer d'un coup autant de
      // requetes que de serveurs a l'API Discord.
      const limit = pLimit(10);
      const resolved = await Promise.all(
        guilds.map((guild) =>
          limit(async () => {
            // Un serveur indisponible côté Discord ne doit pas faire tomber toute la liste.
            const access = await resolveDashboardAccess(client, guild.id, user.userId).catch((err) => {
              if (err instanceof HttpError && err.statusCode === 503) return null;
              throw err;
            });
            if (!access?.canViewDashboard) return null;

            return {
              id: guild.id,
              name: getGuildName(client, guild.id),
              updatedAt: guild.updatedAt.toISOString(),
              accessLevel: (access.level === 'admin' ? 'admin' : 'moderator') as 'admin' | 'moderator',
            };
          })
        )
      );

      // `Promise.all` preserve l'ordre : le tri par `updatedAt` desc est conserve.
      return send(c, { guilds: resolved.filter((entry) => entry !== null) });
    } catch (err) {
      logger.error('GeneralAPI', 'Error listing guilds:', err);
      return fail(c, err, 'Erreur lors de la récupération des serveurs', 'GeneralAPI');
    }
  });

  return router;
}

export function createGuildGeneralRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.on(['GET'], [`${base}`, `${base}/state`], ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    try {
      const state = await getGuildState(client, guildId, access, user.userId, {
        overview: (c.req.query('scope') ?? null) === 'overview',
      });
      if (!state) {
        return send(c, { error: 'Guilde introuvable' }, 404);
      }
      return send(c, state);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      logger.error('GeneralAPI', `Error getting guild state for ${guildId}:`, err);
      const hint = /column|sidebarFavorites|commandRestrictions|channelId/i.test(message)
        ? 'Exécutez les migrations Prisma : bun run db:migrate:deploy'
        : undefined;
      return send(c, {
        error: "Erreur interne de chargement de l'état de la guilde",
        ...(hint ? { hint } : {}),
      }, 500);
    }
  });

  // GET|POST /api/dashboard/guilds/:guildId/emojis
  //
  // Les sélecteurs d'emoji du dashboard (monnaie, objets, quêtes...) ne
  // proposaient que de l'Unicode : un serveur qui a sa propre pièce ne pouvait
  // pas l'utiliser comme symbole de sa monnaie. Cette route expose le jeu
  // d'emojis de la guilde, et laisse en déposer un nouveau sans passer par
  // Discord - l'image est envoyée au serveur et l'emoji y est créé.
  router.on(['GET', 'POST'], `${base}/emojis`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    let emojiGuild = client.guilds.cache.get(guildId) ?? null;
    if (!emojiGuild) {
      emojiGuild = await client.guilds.fetch(guildId).catch(() => null) as Guild | null;
    }
    if (!emojiGuild) return send(c, { error: 'Serveur Discord introuvable' }, 404);
    const guild = emojiGuild;

    // Le nombre d'emplacements suit le niveau de boost, et vaut autant pour les
    // emojis fixes que pour les animés : sans ce chiffre, le dashboard ne peut
    // pas dire pourquoi un dépôt est refusé.
    const slotsForTier = (tier: GuildPremiumTier): number => {
      switch (tier) {
        case GuildPremiumTier.Tier1: return 100;
        case GuildPremiumTier.Tier2: return 150;
        case GuildPremiumTier.Tier3: return 250;
        default: return 50;
      }
    };

    const respondWithEmojis = async (status: number, extra: Record<string, unknown> = {}) => {
      if (guild.emojis.cache.size === 0) {
        await guild.emojis.fetch().catch(() => null);
      }
      const emojis = Array.from(guild.emojis.cache.values())
        .map((emoji) => ({
          id: emoji.id,
          name: emoji.name ?? emoji.id,
          animated: emoji.animated === true,
          available: emoji.available !== false,
          url: emoji.imageURL({ size: 64 }),
          // La forme que Discord attend dans un message ou une réaction.
          mention: `<${emoji.animated ? 'a' : ''}:${emoji.name ?? '_'}:${emoji.id}>`,
        }))
        .sort((a, b) => a.name.localeCompare(b.name, 'fr'));

      return send(c, {
        emojis,
        slots: {
          total: slotsForTier(guild.premiumTier),
          staticUsed: emojis.filter((e) => !e.animated).length,
          animatedUsed: emojis.filter((e) => e.animated).length,
        },
        canUpload: access.canManageSettings
          && guild.members.me?.permissions.has(PermissionFlagsBits.ManageGuildExpressions) === true,
        ...extra,
      }, status);
    };

    if (c.req.method === 'GET') {
      try {
        return await respondWithEmojis(200);
      } catch (err) {
        logger.error('GeneralAPI', `Error listing emojis for ${guildId}:`, err);
        return fail(c, err, 'Erreur lors de la récupération des emojis du serveur', 'GeneralAPI');
      }
    }

    // Créer un emoji modifie le serveur Discord, pas seulement un réglage :
    // c'est une écriture réservée aux administrateurs du dashboard.
    if (!access.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);

    try {
      const body = await readBody<{ name?: string; mimeType?: string; data?: string }>(c);
      const rawName = (body?.name ?? '').trim();
      const mimeType = (body?.mimeType ?? '').trim().toLowerCase();
      const data = body?.data ?? '';

      if (!rawName || !mimeType || !data) return send(c, { error: 'name, mimeType et data sont requis.' }, 400);

      // Discord n'accepte que lettres, chiffres et tirets bas, entre 2 et 32
      // caractères. Corriger silencieusement serait pire : l'utilisateur
      // chercherait ensuite un emoji qui ne porte pas le nom qu'il a saisi.
      if (!/^\w{2,32}$/.test(rawName)) {
        return send(c, { error: "Nom d'emoji invalide : 2 à 32 caractères, lettres, chiffres et tirets bas uniquement." }, 400);
      }

      if (!GUILD_EMOJI_MIME_TYPES.includes(mimeType)) {
        return send(c, { error: 'Format non supporté. Utilisez PNG, JPEG, GIF ou WEBP.' }, 400);
      }

      const buffer = Buffer.from(data, 'base64');
      if (buffer.length === 0) return send(c, { error: 'Image vide ou illisible.' }, 400);
      if (buffer.length > GUILD_EMOJI_MAX_BYTES) {
        return send(c, { error: `Image trop lourde : ${Math.round(GUILD_EMOJI_MAX_BYTES / 1024)} Ko maximum.` }, 413);
      }

      if (!guild.members.me?.permissions.has(PermissionFlagsBits.ManageGuildExpressions)) {
        return send(c, { error: "Le bot n'a pas la permission « Gérer les expressions » sur ce serveur." }, 403);
      }

      const created = await guild.emojis.create({
        attachment: buffer,
        name: rawName,
        reason: `Emoji ajouté depuis le dashboard par ${user.userId}`,
      });

      return await respondWithEmojis(201, {
        created: {
          id: created.id,
          name: created.name ?? rawName,
          animated: created.animated === true,
          url: created.imageURL({ size: 64 }),
          mention: `<${created.animated ? 'a' : ''}:${created.name ?? rawName}:${created.id}>`,
        },
      });
    } catch (err) {
      // Emplacements saturés, image refusée par Discord : le message de l'API
      // est plus utile que « erreur interne », c'est lui qui dit quoi faire.
      const apiMessage = err instanceof DiscordAPIError ? err.message : null;
      logger.error('GeneralAPI', `Error creating emoji for ${guildId}:`, err);
      return send(c, { error: apiMessage ?? "Erreur lors de la création de l'emoji" }, apiMessage ? 400 : 500);
    }
  });

  // GET|POST /api/dashboard/guilds/:guildId/stickers : places disponibles et ajout depuis le Studio.
  router.on(['GET', 'POST'], `${base}/stickers`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const access = c.var.effectiveAccess;
    const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null) as Guild | null;
    if (!guild) return send(c, { error: 'Serveur Discord introuvable' }, 404);
    const canExpress = guild.members.me?.permissions.has(PermissionFlagsBits.ManageGuildExpressions) === true;
    const state = async () => ({
      used: (await guild.stickers.fetch()).size,
      total: [5, 15, 30, 60][guild.premiumTier] ?? 5,
      canUpload: access.canManageSettings && canExpress,
    });

    try {
      if (c.req.method === 'GET') return send(c, await state());
      if (!access.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);

      const body = await readBody<{ name?: string; tags?: string; data?: string }>(c);
      const name = (body?.name ?? '').trim();
      const tags = (body?.tags ?? '').trim();
      if (name.length < 2 || name.length > 30 || tags.length < 2 || tags.length > 200) {
        return send(c, { error: 'Nom (2 à 30 caractères) et emoji associé requis.' }, 400);
      }
      const png = decodePng(body?.data ?? '', GUILD_STICKER_MAX_BYTES);
      if (!png) return send(c, { error: 'Sticker invalide : PNG de 512 Ko maximum.' }, 400);
      if (!canExpress) return send(c, { error: "Le bot n'a pas la permission « Gérer les expressions » sur ce serveur." }, 403);

      await guild.stickers.create({
        file: { attachment: png, name: 'sticker.png' },
        name,
        tags,
        reason: `Sticker ajouté depuis le dashboard par ${c.var.dashboardUser.userId}`,
      });
      return send(c, await state(), 201);
    } catch (err) {
      // Places saturées, emoji refusé : le message de Discord dit quoi faire.
      const apiMessage = err instanceof DiscordAPIError ? err.message : null;
      logger.error('GeneralAPI', `Error handling stickers for ${guildId}:`, err);
      return send(c, { error: apiMessage ?? 'Erreur lors de la gestion des stickers' }, apiMessage ? 400 : 500);
    }
  });

  // POST /api/dashboard/guilds/:guildId/studio/role-icon
  //
  // Le Studio fabrique l'icône ; cette route la pose sur un rôle. Discord ne
  // l'accepte que sur un serveur qui a la fonctionnalité « icônes de rôle »
  // (boost niveau 2) : on le dit avant de tenter, plutôt que de renvoyer une
  // erreur d'API que personne ne saurait lire.
  router.post(`${base}/studio/role-icon`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const user = c.var.dashboardUser;
    if (!c.var.effectiveAccess.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);
    const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null) as Guild | null;
    if (!guild) return send(c, { error: 'Serveur Discord introuvable' }, 404);

    const body = await readBody<{ roleId?: string; mimeType?: string; data?: string }>(c);
    const roleId = (body?.roleId ?? '').trim();
    const mimeType = (body?.mimeType ?? '').trim().toLowerCase();
    if (!/^\d{17,20}$/.test(roleId) || !body?.data) return send(c, { error: 'roleId et data sont requis.' }, 400);
    if (!GUILD_ROLE_ICON_MIME_TYPES.includes(mimeType)) return send(c, { error: 'Format non supporté. Utilisez PNG, JPEG ou WEBP.' }, 400);

    const buffer = Buffer.from(body.data, 'base64');
    if (buffer.length === 0) return send(c, { error: 'Image vide ou illisible.' }, 400);
    if (buffer.length > GUILD_EMOJI_MAX_BYTES) return send(c, { error: `Image trop lourde : ${Math.round(GUILD_EMOJI_MAX_BYTES / 1024)} Ko maximum.` }, 413);

    if (!guild.features.includes('ROLE_ICONS')) {
      return send(c, { error: "Ce serveur n'a pas les icônes de rôle : Discord les réserve aux serveurs boostés niveau 2." }, 400);
    }
    if (!guild.members.me?.permissions.has(PermissionFlagsBits.ManageRoles)) {
      return send(c, { error: "Le bot n'a pas la permission « Gérer les rôles » sur ce serveur." }, 403);
    }
    const role = guild.roles.cache.get(roleId) ?? await guild.roles.fetch(roleId).catch(() => null);
    if (!role) return send(c, { error: 'Rôle introuvable.' }, 404);
    if (!role.editable) return send(c, { error: "Ce rôle est géré par Discord ou placé au-dessus du rôle du bot : il ne peut pas être modifié." }, 400);

    try {
      await role.setIcon(buffer, `Icône de rôle posée depuis le Studio par ${user.userId}`);
      return send(c, { ok: true, roleId: role.id, name: role.name });
    } catch (err) {
      const apiMessage = err instanceof DiscordAPIError ? err.message : null;
      logger.error('GeneralAPI', `Error setting role icon for ${guildId}:`, err);
      return send(c, { error: apiMessage ?? "Erreur lors de la pose de l'icône" }, apiMessage ? 400 : 500);
    }
  });

  // POST /api/dashboard/guilds/:guildId/studio/role-color
  router.post(`${base}/studio/role-color`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    if (!c.var.effectiveAccess.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);
    const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null) as Guild | null;
    if (!guild) return send(c, { error: 'Serveur Discord introuvable' }, 404);

    const body = await readBody<{ roleId?: string; color?: string }>(c);
    const roleId = body?.roleId ?? '';
    const color = body?.color ?? '';
    if (!/^\d{17,20}$/.test(roleId) || !/^#[0-9a-f]{6}$/i.test(color)) return send(c, { error: 'roleId et color sont requis.' }, 400);
    if (!guild.members.me?.permissions.has(PermissionFlagsBits.ManageRoles)) {
      return send(c, { error: "Le bot n'a pas la permission « Gérer les rôles » sur ce serveur." }, 403);
    }
    const role = guild.roles.cache.get(roleId) ?? await guild.roles.fetch(roleId).catch(() => null);
    if (!role) return send(c, { error: 'Rôle introuvable.' }, 404);
    if (!role.editable) return send(c, { error: "Ce rôle est géré par Discord ou placé au-dessus du rôle du bot : il ne peut pas être modifié." }, 400);

    try {
      await role.edit({ colors: { primaryColor: parseInt(color.slice(1), 16) }, reason: `Couleur changée depuis le Studio par ${c.var.dashboardUser.userId}` });
      return send(c, { ok: true });
    } catch (err) {
      const apiMessage = err instanceof DiscordAPIError ? err.message : null;
      logger.error('GeneralAPI', `Error setting role color for ${guildId}:`, err);
      return send(c, { error: apiMessage ?? 'Erreur lors du changement de couleur' }, apiMessage ? 400 : 500);
    }
  });

  // POST /api/dashboard/guilds/:guildId/studio/channel-names
  router.post(`${base}/studio/channel-names`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    if (!c.var.effectiveAccess.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);
    const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null) as Guild | null;
    if (!guild) return send(c, { error: 'Serveur Discord introuvable' }, 404);

    const body = await readBody<{ channels?: Array<{ id?: string; name?: string }> }>(c);
    const list = Array.isArray(body?.channels) ? body.channels : [];
    const valid = list.length > 0 && list.length <= 50
      && list.every((item) => /^\d{17,20}$/.test(item?.id ?? '') && typeof item.name === 'string' && item.name.trim().length > 0 && item.name.length <= 100);
    if (!valid) return send(c, { error: 'Liste de salons invalide : 1 à 50 salons nommés.' }, 400);
    if (!guild.members.me?.permissions.has(PermissionFlagsBits.ManageChannels)) {
      return send(c, { error: "Le bot n'a pas la permission « Gérer les salons » sur ce serveur." }, 403);
    }

    const failed: string[] = [];
    for (const item of list as Array<{ id: string; name: string }>) {
      // Le cache du serveur borne le renommage à ses propres salons.
      const channel = guild.channels.cache.get(item.id);
      if (!channel || channel.isThread()) {
        failed.push(item.id);
        continue;
      }
      // Discord limite à deux renommages par salon en dix minutes et fait alors patienter : on n'attend pas.
      const renamed = await Promise.race([
        channel.setName(item.name, `Renommé depuis le Studio par ${c.var.dashboardUser.userId}`).then(() => true, () => false),
        new Promise<boolean>((resolve) => setTimeout(resolve, 8000, false)),
      ]);
      if (!renamed) failed.push(item.id);
    }
    return send(c, { failed });
  });

  // DELETE /api/dashboard/guilds/:guildId/emojis/:emojiId
  //
  // Le Studio crée plusieurs emojis d'un coup ; sans cette route, une tuile
  // ratée ou un badge à refaire se supprimait uniquement depuis Discord.
  router.delete(`${base}/emojis/:emojiId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const emojiId = c.req.param('emojiId')!;
    const user = c.var.dashboardUser;
    if (!c.var.effectiveAccess.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);
    if (!/^\d{17,20}$/.test(emojiId)) return send(c, { error: 'Identifiant invalide.' }, 400);
    const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null) as Guild | null;
    if (!guild) return send(c, { error: 'Serveur Discord introuvable' }, 404);
    if (!guild.members.me?.permissions.has(PermissionFlagsBits.ManageGuildExpressions)) {
      return send(c, { error: "Le bot n'a pas la permission « Gérer les expressions » sur ce serveur." }, 403);
    }
    const emoji = guild.emojis.cache.get(emojiId) ?? await guild.emojis.fetch(emojiId).catch(() => null);
    if (!emoji) return send(c, { error: 'Emoji introuvable.' }, 404);
    try {
      await emoji.delete(`Emoji supprimé depuis le Studio par ${user.userId}`);
      return send(c, { ok: true });
    } catch (err) {
      const apiMessage = err instanceof DiscordAPIError ? err.message : null;
      logger.error('GeneralAPI', `Error deleting emoji for ${guildId}:`, err);
      return send(c, { error: apiMessage ?? "Erreur lors de la suppression de l'emoji" }, apiMessage ? 400 : 500);
    }
  });

  router.post(`${base}/activate`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    try {
      const isGlobalAdmin = await resolveAdminAccess(client, user.userId);
      const canActivate = isGlobalAdmin || access.level === 'admin';
      if (!canActivate) {
        return send(c, { error: 'Seuls les administrateurs du serveur ou les administrateurs globaux peuvent activer ce serveur.' }, 403);
      }

      const body = await readBody<{ code?: string }>(c);
      const rawCode = body?.code?.trim() || '';
      if (!rawCode) {
        return send(c, { error: "Le code d'activation est requis." }, 400);
      }

      const codeRow = await prisma.activationCode.findUnique({
        where: { code: rawCode.toUpperCase() }
      });

      if (!codeRow) {
        return send(c, { error: "Code d'activation introuvable." }, 404);
      }

      if (!codeRow.isActive || codeRow.usedAt) {
        return send(c, { error: "Ce code d'activation a déjà été utilisé ou est désactivé." }, 400);
      }

      const redeemed = await redeemActivationCode(guildId, rawCode);
      if (redeemed.expiresAt && redeemed.durationMinutes) {
        const { announceTrialStart } = await import('../../../services/system/accessService.js');
        await announceTrialStart(client, guildId, redeemed.expiresAt, redeemed.durationMinutes).catch((err) =>
          logger.warn('GeneralAPI', `Essai non annoncé sur ${guildId} :`, err),
        );
      }
      return send(c, { ok: true, message: 'Le serveur a été activé avec succès.' });
    } catch (err) {
      logger.error('GeneralAPI', `Error activating guild ${guildId}:`, err);
      return fail(c, err, "Erreur lors de l'activation du serveur.", 'GeneralAPI');
    }
  });

  return router;
}

