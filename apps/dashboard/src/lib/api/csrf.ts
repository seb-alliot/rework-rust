/**
 * Jeton CSRF des écritures.
 *
 * Le serveur Rust refuse une écriture sans `X-CSRF-Token`. Il rend le jeton
 * dans la page (`{% csrf %}` de index.html), et le `csrf.js` de Runique le
 * tient à jour à chaque réponse. Sans lui (serveur de Vite en dev), le jeton
 * vient de la session (`csrfToken`). Le bot TypeScript n'en donne pas : les
 * requêtes partent alors sans cet en-tête.
 */
type Fetch = typeof window.fetch;

const READ_METHODS = new Set(['GET', 'HEAD', 'OPTIONS']);

export function withCsrfToken(send: Fetch, apiOrigin: string): Fetch {
  /** Partagé : plusieurs écritures simultanées ne demandent qu'un jeton. */
  let token: Promise<string | null> | null = null;

  /** Le jeton rendu dans la page, `null` hors du rendu de Runique. */
  const tokenInPage = (): string | null =>
    document.querySelector<HTMLInputElement>('input[name="csrf_token"]')?.value || null;

  /** `fromSession` : celui de la page a été refusé, on le redemande. */
  const readToken = (fromSession = false): Promise<string | null> => {
    const inPage = fromSession ? null : tokenInPage();
    if (inPage) return Promise.resolve(inPage);
    token ??= send(`${apiOrigin}/api/auth/session`, {
      credentials: 'include',
      headers: { Accept: 'application/json' },
    })
      .then(async (response) => {
        // 401 : personne n'est connecté, mais le jeton est bien là.
        if (!response.ok && response.status !== 401) throw new Error(`Session: ${response.status}`);
        const body = await response.json();
        return typeof body?.csrfToken === 'string' ? body.csrfToken : null;
      })
      .catch(() => {
        // Panne passagère : la prochaine écriture redemandera.
        token = null;
        return null;
      });
    return token;
  };

  return async (input, init = {}) => {
    const request = input instanceof Request ? input : null;
    const method = (init.method ?? request?.method ?? 'GET').toUpperCase();
    if (READ_METHODS.has(method)) return send(input, init);

    const attempt = (csrfToken: string | null) => {
      if (!csrfToken) return send(request?.clone() ?? input, init);
      const headers = new Headers(init.headers ?? request?.headers);
      headers.set('X-CSRF-Token', csrfToken);
      return send(request?.clone() ?? input, { ...init, headers });
    };

    const known = await readToken();
    const response = await attempt(known);

    // Le serveur a oublié ce jeton (redémarrage, session expirée). Ce refus
    // tombe avant toute route, on peut donc rejouer. Un refus de droits, lui,
    // répond en JSON et ne se rejoue pas.
    const refused = response.status === 403
      && !response.headers.get('Content-Type')?.includes('json');
    if (!known || !refused || init.body instanceof ReadableStream) return response;
    token = null;
    const renewed = await readToken(true);
    return renewed ? attempt(renewed) : response;
  };
}
