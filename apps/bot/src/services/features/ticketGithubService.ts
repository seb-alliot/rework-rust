/**
 * Création d'une issue GitHub depuis un ticket.
 *
 * Une issue peut être publique : le contenu du ticket n'y est jamais copié, ni
 * messages, ni nom ou identifiant du membre. Seuls figurent le résumé écrit par
 * le staff, le type du ticket et son numéro interne. Le jeton est chiffré en
 * base et ne ressort jamais ; l'adresse de l'API est fixe.
 */
import type { TicketGithubIntegration } from '@prisma/client';
import { openSecret, sealSecret } from '../../utils/secretBox.js';

const API = 'https://api.github.com';
const TIMEOUT_MS = 10_000;
const MAX_LABELS = 10;

const REPO = /^[\w.-]{1,100}\/[\w.-]{1,100}$/;
/** Jeton classique (`ghp_`, `gho_`) ou à portée fine (`github_pat_`). */
const TOKEN = /^(ghp_|gho_|github_pat_)[A-Za-z0-9_]{20,255}$/;

export function parseGithubInput(
  body: Record<string, unknown>,
  existing: Pick<TicketGithubIntegration, 'tokenEnc'> | null,
): { data: { repo: string; labels: string[]; tokenEnc: string } } | { error: string } {
  const repo = typeof body.repo === 'string' ? body.repo.trim().replace(/^https:\/\/github\.com\//, '').replace(/\.git$|\/$/g, '') : '';
  if (!REPO.test(repo) || repo.split('/').some((part) => part === '.' || part === '..')) {
    return { error: 'Dépôt invalide : écris « propriétaire/dépôt », par exemple Kotbo-Bot/Kotbo.' };
  }
  const labels = Array.isArray(body.labels)
    ? [...new Set(body.labels.filter((l): l is string => typeof l === 'string').map((l) => l.trim().slice(0, 50)).filter(Boolean))].slice(0, MAX_LABELS)
    : [];
  const token = typeof body.token === 'string' ? body.token.trim() : '';
  if (!token && !existing) return { error: 'Le jeton est obligatoire.' };
  if (token && !TOKEN.test(token)) return { error: 'Ce jeton n’a pas la forme d’un jeton GitHub (ghp_… ou github_pat_…).' };
  return { data: { repo, labels, tokenEnc: token ? sealSecret(token) : existing!.tokenEnc } };
}

async function github(token: string, method: 'GET' | 'POST', path: string, body?: unknown): Promise<Response> {
  return fetch(`${API}${path}`, {
    method,
    headers: {
      authorization: `Bearer ${token}`,
      accept: 'application/vnd.github+json',
      'x-github-api-version': '2022-11-28',
      'user-agent': 'Kotbo',
      ...(body ? { 'content-type': 'application/json' } : {}),
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
}

const failure = (status: number) =>
  status === 401 ? 'HTTP 401 : jeton refusé ou expiré.'
    : status === 403 ? 'HTTP 403 : droits insuffisants ou limite atteinte.'
      : status === 404 ? 'HTTP 404 : dépôt introuvable, ou jeton sans accès à ce dépôt.'
        : status === 410 ? 'HTTP 410 : les issues sont désactivées sur ce dépôt.'
          : `HTTP ${status}`;

/** Lit le dépôt : prouve que le jeton y a accès, et dit s'il est public. */
export async function testGithub(integration: Pick<TicketGithubIntegration, 'repo' | 'tokenEnc'>):
Promise<{ ok: true; isPrivate: boolean; issuesEnabled: boolean } | { ok: false; error: string }> {
  const token = openSecret(integration.tokenEnc);
  if (!token) return { ok: false, error: 'Jeton illisible : saisis-le de nouveau.' };
  try {
    const res = await github(token, 'GET', `/repos/${integration.repo}`);
    if (!res.ok) return { ok: false, error: failure(res.status) };
    const repo = (await res.json()) as { private?: boolean; has_issues?: boolean };
    return { ok: true, isPrivate: repo.private === true, issuesEnabled: repo.has_issues !== false };
  } catch {
    return { ok: false, error: 'GitHub ne répond pas.' };
  }
}
