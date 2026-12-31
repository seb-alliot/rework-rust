/**
 * Marché entre joueurs : tenu par le bot Rust (`guild_adventures::auction_house`). Restent ici
 * les demandes du site et des remises à zéro.
 */
import { askRustBot, tellRustBotEvent } from '../core/askRustBot.js';

const MODULE = 'marketplace';
const LONGEST_ANSWER_MS = 10_000;

/** Achète une annonce depuis le site ; rend le refus à afficher, ou `null` une fois l'achat conclu. */
export async function buyListing(guildId: string, userId: string, listingId: string, locale: string): Promise<string | null> {
  const asked = await askRustBot(MODULE, 'market_buy', guildId, { userId, listingId, locale }, LONGEST_ANSWER_MS);
  if (asked.state === 'unanswered') throw new Error(asked.reason);
  return (asked.answer as { refused?: string } | null)?.refused ?? null;
}

/** Ferme les annonces d'objets supprimés du catalogue : chaque mise revient à son enchérisseur. */
export async function closeListingsOfDeletedItems(guildId: string, items: { id: string; name: string }[]): Promise<void> {
  if (items.length === 0) return;
  await tellRustBotEvent(MODULE, 'market_items_deleted', guildId, { items: items.map(({ id, name }) => ({ id, name })) });
}

/** Ferme toutes les annonces d'un serveur dont les profils viennent d'être effacés, sans rien rendre. */
export async function closeListingsAfterReset(guildId: string): Promise<void> {
  await tellRustBotEvent(MODULE, 'market_reset', guildId, {});
}
