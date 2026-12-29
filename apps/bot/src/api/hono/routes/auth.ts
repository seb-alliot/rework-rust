import { OpenAPIHono } from '@hono/zod-openapi';
import type { Context } from 'hono';
import { logger } from '../../../utils/logger.js';
import { fetchExternal } from '../../../utils/http.js';
import {
  getDiscordClientId,
  getDiscordClientSecret,
  getDiscordRedirectUri,
  getDashboardUrl,
} from '../../shared.js';
import {
  createDashboardSession,
  makeSessionCookie,
} from '../../auth/sessionStore.js';
import { customDomainForHost } from '../../../services/system/customDomain.js';
import { openSecret } from '../../../utils/secretBox.js';
import { readAttributionCookie, verifyInviteState } from '../../shared/inviteAttribution.js';
import { recordGuildAttribution } from '../../../services/analytics/acquisitionService.js';

export const authRouter = new OpenAPIHono();

const OAUTH_COOKIE_MAX_AGE = 300;

function cookieSecurity(): string {
  return process.env.NODE_ENV === 'production' ? '; Secure' : '';
}

function oauthCookie(name: string, value: string, maxAge = OAUTH_COOKIE_MAX_AGE): string {
  return `${name}=${encodeURIComponent(value)}; Path=/; HttpOnly${cookieSecurity()}; SameSite=Lax; Max-Age=${maxAge}`;
}

function appendCookies(headers: Headers, cookies: string[]): void {
  for (const cookie of cookies) headers.append('Set-Cookie', cookie);
}

function clearOAuthCookies(): string[] {
  return ['kotbo_oauth_state', 'kotbo_oauth_verifier', 'kotbo_oauth_return_to'].map((name) =>
    oauthCookie(name, '', 0),
  );
}

function parseCookies(cookieHeader: string): Record<string, string> {
  if (!cookieHeader) return {};
  return Object.fromEntries(
    cookieHeader.split(';').map((entry) => {
      const [name, ...value] = entry.trim().split('=');
      try {
        return [name, decodeURIComponent(value.join('='))];
      } catch {
        return [name, value.join('=')];
      }
    }),
  );
}

function safeReturnTo(value: string | undefined): string {
  if (!value || !value.startsWith('/') || value.startsWith('//')) return '/';
  return value;
}

type OAuthTarget = {
  clientId: string;
  clientSecret: string;
  redirectUri: string;
  dashboardUrl: string;
  /** Serveur sur lequel ouvrir le dashboard après connexion (domaine perso). */
  guildId: string | null;
};

/**
 * Application Discord à utiliser. Sur le domaine perso d'un serveur, c'est la
 * sienne : l'URL de retour de son domaine n'est déclarée que là.
 */
function resolveOAuthTarget(c: Context): OAuthTarget | null {
  const custom = customDomainForHost(c.req.header('host'));
  if (custom) {
    let secret: string | null = null;
    try { secret = openSecret(custom.sealedClientSecret); } catch { secret = null; }
    if (!secret) return null;
    return {
      clientId: custom.clientId,
      clientSecret: secret,
      redirectUri: `https://${custom.host}/api/auth/discord/callback`,
      dashboardUrl: `https://${custom.host}`,
      guildId: custom.guildId,
    };
  }
  return {
    clientId: getDiscordClientId(),
    clientSecret: getDiscordClientSecret(),
    redirectUri: getDiscordRedirectUri(),
    dashboardUrl: getDashboardUrl().replace(/\/$/, ''),
    guildId: null,
  };
}

authRouter.get('/api/auth/discord/callback', async (c) => {
  const target = resolveOAuthTarget(c);
  const dashboardUrl = target?.dashboardUrl ?? getDashboardUrl().replace(/\/$/, '');
  const code = c.req.query('code');
  const state = c.req.query('state');

  // Retour d'une *invitation du bot*, et non d'une connexion.
  //
  // L'ecran d'autorisation d'un bot revient sur la meme adresse que la
  // connexion - une application Discord n'a qu'une liste de redirections, et
  // celle-ci est la seule declaree. Mais il n'y a ni `state` ni verificateur
  // PKCE : ce trajet-la n'a jamais demarre par `startDiscordOAuth`. La garde
  // ci-dessous le prenait donc pour un etat invalide et renvoyait sur
  // `/login`, d'ou la session encore valide ramenait sur `/` - le serveur qui
  // venait d'etre equipe etait perdu en route, et avec lui le parcours de
  // configuration qu'il devait ouvrir.
  //
  // `guild_id` est ce que Discord ajoute a ce retour, et lui seul : il dit
  // *quel* serveur vient de recevoir le bot. On le rend a « Mes serveurs »,
  // qui sait attendre l'arrivee effective du bot puis entrer dedans.
  const installedGuildId = c.req.query('guild_id');
  if (installedGuildId && /^\d{17,20}$/.test(installedGuildId)) {
    const attrFromState = verifyInviteState(state ?? undefined);
    const attr = attrFromState ?? readAttributionCookie(c.req.header('cookie'));
    if (attr) {
      await recordGuildAttribution(installedGuildId, {
        source: attr.source,
        content: attr.content,
        campaign: attr.campaign,
      });
    }

    const redirectUrl = `${dashboardUrl}/onboarding?guild_id=${installedGuildId}`;
    if (attrFromState?.popup) {
      const allowedOrigins = ['https://kotbo.fr', 'https://www.kotbo.fr'];
      try {
        allowedOrigins.push(new URL(dashboardUrl).origin);
      } catch {
        // ignore invalid dashboardUrl
      }
      if (process.env.NODE_ENV !== 'production') {
        allowedOrigins.push('http://localhost:5173', 'http://localhost:4173', 'http://127.0.0.1:5173', 'http://127.0.0.1:4173');
      }
      const payloadJson = JSON.stringify({
        type: 'KOTBO_BOT_INSTALLED',
        guildId: installedGuildId,
        redirectUrl,
      }).replace(/</g, '\\u003c');
      const originsJson = JSON.stringify(Array.from(new Set(allowedOrigins))).replace(/</g, '\\u003c');
      const safeHref = redirectUrl.replace(/"/g, '&quot;');

      return c.html(
        `<!doctype html>
<html lang="fr">
<head><meta charset="utf-8"><title>Kotbo — Installation terminée</title></head>
<body style="margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#09090b;color:#f4f4f5;font-family:system-ui,-apple-system,sans-serif;text-align:center;padding:24px;">
  <div>
    <p style="font-size:16px;font-weight:600;margin:0 0 12px;">Kotbo a rejoint ton serveur !</p>
    <p style="font-size:14px;color:#a1a1aa;margin:0 0 18px;">Redirection vers la configuration…</p>
    <a href="${safeHref}" style="display:inline-block;padding:10px 18px;border-radius:10px;background:#4f46e5;color:#fff;text-decoration:none;font-size:14px;font-weight:600;">Continuer vers le tableau de bord</a>
  </div>
  <script>
    (function () {
      var payload = ${payloadJson};
      var origins = ${originsJson};
      try {
        if (window.opener && !window.opener.closed) {
          for (var i = 0; i < origins.length; i++) {
            try { window.opener.postMessage(payload, origins[i]); } catch (e) {}
          }
          window.close();
        }
      } catch (e) {}
      setTimeout(function () {
        window.location.replace(payload.redirectUrl);
      }, 350);
    })();
  </script>
</body>
</html>`,
        200,
      );
    }

    return c.redirect(redirectUrl, 302);
  }
  const cookies = parseCookies(c.req.header('cookie') ?? '');
  const returnTo = safeReturnTo(cookies.kotbo_oauth_return_to);

  if (!target || !code || !state || !cookies.kotbo_oauth_state || state !== cookies.kotbo_oauth_state || !cookies.kotbo_oauth_verifier) {
    appendCookies(c.res.headers, clearOAuthCookies());
    return c.redirect(`${dashboardUrl}/login?error=invalid_state`, 302);
  }

  try {
    const tokenResponse = await fetchExternal('https://discord.com/api/oauth2/token', {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: new URLSearchParams({
        client_id: target.clientId,
        client_secret: target.clientSecret,
        grant_type: 'authorization_code',
        code,
        redirect_uri: target.redirectUri,
        code_verifier: cookies.kotbo_oauth_verifier,
      }),
    });
    const tokenData = await tokenResponse.json() as {
      access_token?: string;
      refresh_token?: string;
      expires_in?: number;
      error?: string;
    };
    if (!tokenResponse.ok || !tokenData.access_token) {
      throw new Error(`Discord token exchange failed: ${tokenData.error ?? tokenResponse.status}`);
    }

    const userResponse = await fetchExternal('https://discord.com/api/users/@me', {
      headers: { Authorization: `Bearer ${tokenData.access_token}` },
    });
    const user = await userResponse.json() as {
      id?: string;
      username?: string;
      avatar?: string | null;
    };
    if (!userResponse.ok || !user.id || !user.username) throw new Error('Discord user fetch failed');

    const session = await createDashboardSession({
      userId: user.id,
      username: user.username,
      avatar: user.avatar ?? null,
      discordAccessToken: tokenData.access_token,
      discordRefreshToken: tokenData.refresh_token ?? null,
      discordExpiresIn: tokenData.expires_in ?? 604800,
    });

    appendCookies(c.res.headers, [...clearOAuthCookies(), makeSessionCookie(session.id)]);
    // Sur un domaine perso, on arrive sur son serveur (?guild= est lu par lib/guildFromUrl.ts).
    const landing = target.guildId && returnTo === '/' ? `/?guild=${target.guildId}` : returnTo;
    return c.redirect(`${dashboardUrl}${landing}`, 302);
  } catch (error) {
    // invalid_grant : code OAuth déjà utilisé ou expiré (page de retour rechargée).
    const level = String(error).includes('invalid_grant') ? 'warn' : 'error';
    logger[level]('Auth', 'OAuth authorization-code callback error:', error);
    appendCookies(c.res.headers, clearOAuthCookies());
    return c.redirect(`${dashboardUrl}/login?error=auth_failed`, 302);
  }
});

