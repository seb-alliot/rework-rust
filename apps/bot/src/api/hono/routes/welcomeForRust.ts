import type { Context, Hono } from 'hono';
import { DiscordAPIError, type Client, type Guild, type GuildMember } from 'discord.js';
import { cardPalette, defaultCardDesign, parseCardDesign } from '@kotbo/shared/welcomeCard';
import { autoAssignClanOnJoin, syncMemberClanFromDcLink } from '../../../services/community/clanService.js';
import { checkMemberCountTriggers } from '../../../services/core/ctfTriggerService.js';
import { normalizeCardBackground, normalizeHexColor } from '../../../services/features/welcomeAppearance.js';
import { generateWelcomeCard, getOrCreateWelcomeConfig } from '../../../services/features/welcomeGoodbyeService.js';
import { admitJoiningMember, wasRefusedOnArrival } from '../../../services/moderation/joinAdmissionService.js';
import { humanCount } from '../../../utils/placeholders.js';
import { isDiscordId } from './afterRustWrite.js';

type ReadJson = (c: Context) => Promise<Record<string, unknown>>;

/** Durée de vie d'un verdict dans `joinAdmissionService`. */
const VERDICT_TTL_MS = 60_000;

/** Les deux bots reçoivent l'événement à quelques millisecondes près : 3 s au plus pour que le cache le montre. */
async function until(isDone: () => boolean): Promise<void> {
  for (let i = 0; i < 30 && !isDone(); i++) await new Promise((resolve) => setTimeout(resolve, 100));
}

/** `null` : parti. Toute autre erreur remonte, et le bot Rust redemande. */
async function memberOf(guild: Guild, userId: string): Promise<GuildMember | null> {
  const cached = guild.members.cache.get(userId);
  if (cached) return cached;
  try {
    return await guild.members.fetch(userId);
  } catch (err) {
    if (err instanceof DiscordAPIError && (err.code === 10007 || err.code === 10013)) return null;
    throw err;
  }
}

const countsOf = (guild: Guild) => ({ members: guild.memberCount, humans: humanCount(guild) });

/** Ce que le module d'accueil, passé en Rust, demande encore à ce processus. */
export function registerWelcomeRoutes(router: Hono, client: Client, readJson: ReadJson): void {
  // 503 tant que Discord n'est pas prêt : le bot Rust redemande, rien n'est perdu.
  const served = (guildId: unknown): Guild | null =>
    client.isReady() && isDiscordId(guildId) ? client.guilds.cache.get(guildId) ?? null : null;
  const unavailable = (c: Context) => c.json({ error: 'Serveur indisponible.' }, 503);

  // { guildId, userId, isChecked? } : le verdict de l'arrivée, partagé avec `eventBusBridge`.
  // `isChecked` : le bot Rust l'a déjà laissé entrer.
  router.post('/api/internal/welcome/admission', async (c) => {
    const { guildId, userId, isChecked } = await readJson(c);
    if (!isDiscordId(userId)) return c.json({ error: 'Membre illisible.' }, 400);
    const guild = served(guildId);
    if (!guild) return unavailable(c);
    await until(() => guild.members.cache.has(userId));
    const member = await memberOf(guild, userId);
    if (!member) {
      const refused = await wasRefusedOnArrival(guild.id, userId);
      return c.json({ verdict: refused ? 'refused' : 'gone', ...countsOf(guild) });
    }
    // Verdict oublié mais membre toujours là : il a été admis. Refaire les
    // contrôles compterait son arrivée deux fois dans la détection de raid.
    const joinedAt = member.joinedTimestamp ?? 0;
    const isForgotten = Date.now() - joinedAt > VERDICT_TTL_MS && joinedAt >= (client.readyTimestamp ?? 0);
    const admitted = isChecked === true || isForgotten || await admitJoiningMember(member);
    return c.json({ verdict: admitted ? 'admitted' : 'refused', ...countsOf(guild) });
  });

  // { guildId, userId }
  router.post('/api/internal/welcome/departure', async (c) => {
    const { guildId, userId } = await readJson(c);
    if (!isDiscordId(userId)) return c.json({ error: 'Membre illisible.' }, 400);
    const guild = served(guildId);
    if (!guild) return unavailable(c);
    await until(() => !guild.members.cache.has(userId));
    return c.json({ refused: await wasRefusedOnArrival(guild.id, userId), ...countsOf(guild) });
  });

  // { guildId }
  router.post('/api/internal/welcome/counts', async (c) => {
    const guild = served((await readJson(c)).guildId);
    return guild ? c.json(countsOf(guild)) : unavailable(c);
  });

  // { guildId, userId, username, kind } : la carte en PNG.
  router.post('/api/internal/welcome/card', async (c) => {
    const { guildId, userId, username, kind } = await readJson(c);
    if (!isDiscordId(userId) || typeof username !== 'string' || (kind !== 'welcome' && kind !== 'leave' && kind !== 'boost')) {
      return c.json({ error: 'Carte illisible.' }, 400);
    }
    const guild = served(guildId);
    if (!guild) return unavailable(c);
    const config = await getOrCreateWelcomeConfig(guild.id);
    // Un membre parti n'a plus que son nom : sa carte n'a pas d'avatar.
    const departed = { id: userId, guild, displayName: username, user: { username } };
    const member = kind === 'leave' ? departed : await memberOf(guild, userId) ?? departed;
    const [url, design] = kind === 'welcome'
      ? [config.welcomeImageUrl, parseCardDesign(config.welcomeCardDesign)
        ?? defaultCardDesign(cardPalette(normalizeCardBackground(config.welcomeCardBackground), normalizeHexColor(config.welcomeCardColor)))] as const
      : kind === 'leave'
        ? [config.leaveImageUrl, parseCardDesign(config.leaveCardDesign)] as const
        : [config.boostImageUrl, parseCardDesign(config.boostCardDesign)] as const;
    const png = await generateWelcomeCard(member, kind, url, design);
    return c.body(new Uint8Array(png), 200, { 'Content-Type': 'image/png' });
  });

  // { guildId, userId } : d'abord le clan du double compte, puis l'attribution automatique.
  router.post('/api/internal/welcome/clan', async (c) => {
    const { guildId, userId } = await readJson(c);
    if (!isDiscordId(userId)) return c.json({ error: 'Membre illisible.' }, 400);
    const guild = served(guildId);
    if (!guild) return unavailable(c);
    await syncMemberClanFromDcLink(guild.id, userId, null);
    const member = await memberOf(guild, userId);
    if (member) await autoAssignClanOnJoin(guild.id, member);
    return c.body(null, 204);
  });

  // { guildId }
  router.post('/api/internal/welcome/member-count', async (c) => {
    const guild = served((await readJson(c)).guildId);
    if (!guild) return unavailable(c);
    await checkMemberCountTriggers(guild, client);
    return c.body(null, 204);
  });
}
