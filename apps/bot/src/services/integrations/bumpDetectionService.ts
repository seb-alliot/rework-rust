/**
 * Rappel de bump - détection automatique.
 *
 * Kotbo n'a rien à configurer pour savoir qu'un bump a eu lieu : il écoute les
 * réponses publiques des bots de bump connus déclenchées par la commande
 * `/bump`, et en tient l'état à jour tout seul (`BumpState`, une ligne par
 * serveur et par fournisseur). Le reste (rappel envoyé au bon moment, badge Pulse, lecture par
 * l'IA) se branche sur cet état sans logique de détection dupliquée ailleurs.
 *
 * Reconnaissance à deux niveaux, volontairement redondants :
 *  - le nom d'utilisateur du bot (normalisé, insensible aux emoji/accents),
 *    pour savoir QUI a répondu ;
 *  - le nom de la commande d'interaction à l'origine du message
 *    (`message.interaction?.commandName === 'bump'`), pour savoir à QUOI il
 *    répond. Un bot de bump peut aussi poster d'autres messages (top serveurs,
 *    pub) qu'on ne veut surtout pas confondre avec un bump.
 *
 * Un bot de bump refuse en général un `/bump` prématuré par une réponse
 * éphémère (visible seulement par qui a tapé la commande) : ce message
 * n'atteint jamais la gateway comme un message de salon normal, donc ce
 * service ne le voit jamais. Une réponse publique qui coche les deux critères
 * ci-dessus est donc, en pratique, un bump réussi.
 *
 * Les cooldowns ci-dessous sont ceux documentés par chaque service au moment
 * de l'écriture ; seul celui de Disboard (2h) est stable de longue date. Si un
 * fournisseur change sa politique, corriger `cooldownMinutes` dans
 * `BUMP_PROVIDERS` suffit - aucune autre logique n'en dépend.
 */
import prisma from '../../utils/db.js';

export interface BumpStatus {
  provider: string;
  providerLabel: string;
  lastBumpAt: Date;
  lastBumpUserId: string | null;
  nextBumpAt: Date;
  /** Vrai si la fenêtre de bump est déjà ouverte. */
  overdue: boolean;
  overdueMinutes: number;
  reminderChannelId: string;
}

/** Lecture seule, utilisée par le badge Pulse et les outils MCP lus par l'IA. */
export async function getBumpStatus(guildId: string): Promise<BumpStatus | null> {
  // Plusieurs fournisseurs possibles : on montre celui du dernier bump.
  const state = await prisma.bumpState.findFirst({ where: { guildId }, orderBy: { lastBumpAt: 'desc' } });
  if (!state) return null;

  const now = Date.now();
  const overdueMs = now - state.nextBumpAt.getTime();

  return {
    provider: state.provider,
    providerLabel: state.providerLabel,
    lastBumpAt: state.lastBumpAt,
    lastBumpUserId: state.lastBumpUserId,
    nextBumpAt: state.nextBumpAt,
    overdue: overdueMs >= 0,
    overdueMinutes: overdueMs > 0 ? Math.floor(overdueMs / 60_000) : 0,
    reminderChannelId: state.lastChannelId,
  };
}
