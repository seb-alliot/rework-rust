/**
 * referralService.ts
 *
 * Parrainage : chaque utilisateur Discord a un code. Un serveur qui le saisit à
 * sa première souscription obtient l'essai gratuit (`TRIAL_DAYS`) et une remise
 * sur sa première facture (`REFERRAL_DISCOUNT_PERCENT`). Sans code, pas d'essai.
 *
 * L'usage du code est porté par `BillingTrial.referralCode` : un essai par
 * compte et par serveur, donc un parrainage par filleul, avec les mêmes verrous.
 */

import prisma, { prismaRead } from '../../utils/db.js';

const CODE_PREFIX = 'KOTBO-';

/** Code saisi à la main : casse et espaces ignorés, préfixe facultatif. */
export function normalizeReferralCode(raw: string): string {
  const compact = raw.trim().toUpperCase().replace(/\s+/g, '');
  return compact.startsWith(CODE_PREFIX) ? compact : `${CODE_PREFIX}${compact}`;
}

export type ReferralRefusal = 'unknown_code' | 'own_code';

/** Code saisi par un filleul : le code canonique, ou la raison du refus. */
export async function resolveReferralCode(
  raw: string,
  discordUserId: string,
): Promise<{ ok: true; code: string } | { ok: false; reason: ReferralRefusal }> {
  const code = normalizeReferralCode(raw);
  const row = await prisma.referralCode.findUnique({ where: { code }, select: { discordUserId: true } });
  if (!row) return { ok: false, reason: 'unknown_code' };
  if (row.discordUserId === discordUserId) return { ok: false, reason: 'own_code' };
  return { ok: true, code };
}

/**
 * Serveurs parrainés qui ont réellement payé, pour le succès « Parrain ».
 *
 * Un essai démarré ne suffit pas : résilié avant sa première facture, il ne
 * coûte rien, et un second compte Discord donnerait le succès gratuitement. La
 * facture à 0 € de l'essai est écartée pour la même raison.
 */
export async function countPaidReferrals(discordUserId: string): Promise<number> {
  const own = await prismaRead.referralCode.findUnique({ where: { discordUserId }, select: { code: true } });
  if (!own) return 0;

  const trials = await prismaRead.billingTrial.findMany({
    where: { referralCode: own.code, subscriptionId: { not: null } },
    select: { subscriptionId: true },
  });
  const subscriptionIds = trials.flatMap((trial) => (trial.subscriptionId ? [trial.subscriptionId] : []));
  if (subscriptionIds.length === 0) return 0;

  const paid = await prismaRead.billingInvoice.findMany({
    where: { subscriptionId: { in: subscriptionIds }, status: 'paid', amountPaidCents: { gt: 0 } },
    distinct: ['subscriptionId'],
    select: { subscriptionId: true },
  });
  return paid.length;
}
