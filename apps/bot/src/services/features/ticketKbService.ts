/**
 * Base de connaissances des tickets : articles rédigés une fois, postés par le
 * staff (`/kb`) ou proposés au membre avant qu'il n'ouvre un ticket.
 *
 * La mise en correspondance est volontairement simple et sans IA : un mot-clé
 * présent dans le texte du membre, ou à défaut plusieurs mots du titre. Le
 * résultat est une suggestion, jamais une réponse automatique.
 */

export const KB_TITLE_MAX = 100;
export const KB_CONTENT_MAX = 3500;
export const KB_MAX_KEYWORDS = 30;
export type KbArticleData = {
  title: string;
  category: string | null;
  content: string;
  keywords: string[];
  ticketTypeIds: string[];
  enabled: boolean;
  position: number;
};

/**
 * Valide un article venu du dashboard ou de l'API : mêmes bornes partout.
 * `base` complète un article existant, pour qu'un PATCH partiel ne l'efface pas.
 */
export function parseKbArticleInput(
  body: Record<string, unknown>,
  base: Partial<KbArticleData> = {},
): { data: KbArticleData } | { error: string } {
  const text = (value: unknown, max: number) => (typeof value === 'string' ? value.trim().slice(0, max) : '');
  const list = (value: unknown, max: number, each: number) =>
    Array.isArray(value)
      ? [...new Set(value.filter((v): v is string => typeof v === 'string').map((v) => v.trim().slice(0, each)).filter(Boolean))].slice(0, max)
      : undefined;

  const title = body.title === undefined ? base.title ?? '' : text(body.title, KB_TITLE_MAX);
  if (!title) return { error: 'Le titre est obligatoire.' };
  // Au-delà, le texte ne tiendrait pas dans une description d'encart Discord.
  const content = body.content === undefined ? base.content ?? '' : text(body.content, KB_CONTENT_MAX);
  if (!content) return { error: 'Le contenu est obligatoire.' };

  const position = Number(body.position);
  return {
    data: {
      title,
      category: body.category === undefined ? base.category ?? null : text(body.category, 60) || null,
      content,
      keywords: list(body.keywords, KB_MAX_KEYWORDS, 40) ?? base.keywords ?? [],
      ticketTypeIds: list(body.ticketTypeIds, 25, 100) ?? base.ticketTypeIds ?? [],
      enabled: typeof body.enabled === 'boolean' ? body.enabled : base.enabled ?? true,
      position: Number.isFinite(position) ? Math.max(0, Math.floor(position)) : base.position ?? 0,
    },
  };
}
