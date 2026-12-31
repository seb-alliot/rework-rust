import { type GuildMember } from 'discord.js';
import {
  CARD_HEIGHT,
  CARD_WIDTH,
  defaultCardDesign,
  drawCard,
  type CardDesign,
} from '@kotbo/shared/welcomeCard';
import { createCanvas, loadImage, type Image } from '@napi-rs/canvas';
import prisma from '../../utils/db.js';
import { canvasFont, ensureCanvasFonts } from '../../utils/canvasFonts.js';
import { fetchExternal } from '../../utils/http.js';
import { logger } from '../../utils/logger.js';
import { humanCount, resolvePlaceholders, type PlaceholderMember } from '../../utils/placeholders.js';
import { assertWebhookUrlReachable } from '../integrations/outgoingWebhookSecurity.js';
import { sniffImage } from '../site/siteUploads.js';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
import { encodeCanvas } from '../../utils/canvasEncode.js';

type DepartedMember = PlaceholderMember & Pick<GuildMember, 'guild'>;
/** Membre dessiné sur une carte ; un membre parti n'a plus que son compte. */
type CardMember = DepartedMember & { user: Partial<Pick<GuildMember['user'], 'displayAvatarURL'>> };

/**
 * Récupère ou initialise la configuration d'accueil d'une guilde
 */
export async function getOrCreateWelcomeConfig(guildId: string) {
  let config = await prisma.welcomeConfig.findUnique({
    where: { guildId },
  });

  if (!config) {
    const locale = await resolveGuildLocale(guildId);
    config = await prisma.welcomeConfig.create({
      data: {
        guildId,
        welcomeEnabled: false,
        welcomeMessage: m.x6_welcome_default_welcome({ user: '{user}' }, { locale }),
        welcomeImageEnabled: false,
        leaveEnabled: false,
        leaveMessage: m.x6_welcome_default_leave({ user: '{user}' }, { locale }),
        boostEnabled: false,
        boostMessage: m.x6_welcome_default_boost({ user: '{user}' }, { locale }),
        boostImageEnabled: false,
        tagAutoRoleEnabled: false,
      },
    });
  }
  return config;
}

const MAX_BACKGROUND_BYTES = 8 * 1024 * 1024;

async function loadBackgroundImage(rawUrl?: string | null): Promise<Image | null> {
  const trimmed = rawUrl?.trim();
  if (!trimmed) return null;
  try {
    const safeUrl = await assertWebhookUrlReachable(trimmed);
    const response = await fetchExternal(safeUrl, { redirect: 'error' }, 5000);
    if (!response.ok) return null;
    const bytes = Buffer.from(await response.arrayBuffer());
    if (bytes.length === 0 || bytes.length > MAX_BACKGROUND_BYTES) return null;
    const kind = sniffImage(bytes);
    if (!kind || kind === 'avif') return null;
    return await loadImage(bytes);
  } catch (err) {
    logger.warn('WelcomeGoodbyeService', `Fond personnalisé ignoré (${trimmed}) :`, err);
    return null;
  }
}

/**
 * Génère la carte PNG d'arrivée, de départ ou de boost.
 */
export async function generateWelcomeCard(
  member: CardMember,
  kind: 'welcome' | 'leave' | 'boost',
  backgroundUrl?: string | null,
  design: CardDesign | null = null,
): Promise<Buffer> {
  ensureCanvasFonts();
  const locale = await resolveGuildLocale(member.guild.id, member.guild.preferredLocale);
  const title = kind === 'leave' ? m.wce_card_leave({}, { locale })
    : kind === 'boost' ? m.x6_welcome_card_thanks({}, { locale })
      : m.x6_welcome_card_welcome({}, { locale });
  const subtitle = m.x6_welcome_card_member_count({ count: humanCount(member.guild), guild: member.guild.name.toUpperCase() }, { locale });

  const avatarUrl = member.user.displayAvatarURL?.({ extension: 'png', size: 256 });
  const [avatar, background] = await Promise.all([
    avatarUrl ? loadImage(avatarUrl).catch(() => null) : null,
    loadBackgroundImage(backgroundUrl),
  ]);

  const canvas = createCanvas(CARD_WIDTH, CARD_HEIGHT);
  drawCard(canvas.getContext('2d'), design ?? defaultCardDesign(), {
    avatar,
    background,
    font: canvasFont,
    // `{user}` mentionnerait par identifiant : sur une image, le pseudo.
    text: (template) => resolvePlaceholders(
      template
        .replaceAll('{title}', title)
        .replaceAll('{subtitle}', subtitle)
        .replaceAll('{user}', '{username}')
        .replaceAll('{utilisateur}', '{username}'),
      { guild: member.guild, member },
    ),
  });

  return encodeCanvas(canvas, 'png');
}
