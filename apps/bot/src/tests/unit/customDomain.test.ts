import { describe, expect, test } from 'bun:test';
import { customDomainGate, normalizeCustomDomain } from '../../services/system/customDomain.js';
import { customBotOnlyGuild } from '../../utils/guildOwnership.js';

describe('domaine du dashboard perso', () => {
  test("ne garde que le nom d'hôte, en minuscules", () => {
    expect(normalizeCustomDomain(' https://Panel.MonServeur.fr/login?x=1 ')).toBe('panel.monserveur.fr');
    expect(normalizeCustomDomain('panel.monserveur.fr:8443')).toBe('panel.monserveur.fr');
    expect(normalizeCustomDomain('panel.monserveur.fr.')).toBe('panel.monserveur.fr');
  });

  test('refuse les saisies qui ne sont pas des domaines publics', () => {
    for (const bad of ['', 'localhost', 'monserveur', '192.168.1.10', 'dash.kotbo.fr', 'kotbo.fr', 'a b.fr', 'pan`el.fr']) {
      expect(normalizeCustomDomain(bad)).toBeNull();
    }
  });

  describe('cloisonnement sur le domaine perso', () => {
    const own = '123456789012345678';
    const other = '223456789012345678';
    const staff = '423456789012345678';
    const gate = (path: string) => customDomainGate({ guildIds: [own, staff] }, path);

    test('laisse passer son serveur et les routes de connexion', () => {
      for (const ok of [`/api/dashboard/guilds/${own}/settings`, '/api/dashboard/guilds', '/api/auth/session', '/api/config', '/api/user/me', '/api/user/guilds','/api/branding', '/api/report-feedback', '/api/feedback/mine', `/api/public/tickets/${own}/info`, '/api/public/tickets/track/tkt_abc', `/api/public/guilds/${own}/theme`, `/api/site-admin/${own}`, '/api/dashboard/ws', `/api/user/wrapped/guilds/${own}/status`]) {
        expect(gate(ok)).toBeNull();
      }
    });

    test("laisse passer les retours, le rapport d'erreur et le ticket web de son serveur", () => {
      for (const ok of [
        '/api/report-feedback',
        '/api/report-error',
        '/api/feedback/mine',
        '/api/feedback/abc123/messages',
        `/api/public/tickets/${own}/info`,
        `/api/public/tickets/${own}`,
        '/api/public/tickets/track/jeton-de-suivi',
        '/api/public/tickets/track/jeton-de-suivi/reply',
      ]) {
        expect(gate(ok)).toBeNull();
      }
    });

    test('laisse passer les formulaires publics (le serveur est vérifié par la route)', () => {
      expect(gate('/api/public/forms/cmabc123')).toBeNull();
      expect(gate('/api/public/forms/cmabc123/submit')).toBeNull();
      expect(gate('/api/public/custom-forms/cmabc123')).toBeNull();
      expect(gate('/api/public/custom-forms/cmabc123/submit')).toBeNull();
    });

    test("refuse le ticket web d'un autre serveur", () => {
      expect(gate(`/api/public/tickets/${other}/info`)?.status).toBe(403);
      expect(gate(`/api/public/tickets/${other}`)?.status).toBe(403);
    });

    test('laisse passer le serveur staff lié', () => {
      expect(gate(`/api/dashboard/guilds/${staff}/settings`)).toBeNull();
    });

    test('laisse passer les identifiants de membres, salons et rôles', () => {
      for (const ok of [`/api/dashboard/guilds/${own}/analytics/members/${other}`, `/api/dashboard/guilds/${own}/analytics/channels/${other}`, `/api/dashboard/users/${other}/profile`]) {
        expect(gate(ok)).toBeNull();
      }
    });

    test('refuse tout autre serveur, même encodé ou mêlé à son serveur', () => {
      for (const bad of [
        `/api/dashboard/guilds/${other}/settings`,
        `/api/dashboard/guilds/${own}/analytics/servers/${other}`,
        `/api/dashboard/guilds/${own}/emoji-bans/sources/${other}`,
        `/api/dashboard/guilds/${own}/billing/network/guilds/${other}`,
        `/api/dashboard/billing/owned/${other}/portal`,
        `/api/site-admin/${other}`,
        `/api/public/tickets/${other}`,
        `/api/public/shop/${other}`,
        `/api/public/appeal/${other}/submit`,
        `/api/shop-admin/${other}/offers`,
        `/api/site/collab/${other}/page`,
        `/api/dashboard/guilds/%32${other.slice(1)}/x`,
      ]) {
        expect(gate(bad)?.status).toBe(403);
      }
    });

    test('ferme admin, facturation, MCP, interne et chemins douteux', () => {
      for (const closed of ['/api/admin/guilds', '/api/billing/checkout', '/api/mcp/x', '/api/internal/custom-domains/traefik', '/api/public/invite', '/api/site-editor/mine', '/api/brandingx/..', '/api/user/servers', '/api/user/me/tickets', '/api/configx', '/api/report-feedbackx', '/api/feedbackx/mine', '/api/public/ticketsx/1', '/']) {
        expect(gate(closed)?.status).toBeGreaterThanOrEqual(400);
      }
      expect(gate('/api/dashboard/../admin/guilds')?.status).toBe(400);
      expect(gate('/api/dashboard/%2e%2e/admin')?.status).toBe(400);
      expect(gate('/api/dashboard/%E0%A4%A')?.status).toBe(400);
    });
  });

  test('un bot perso n’est autorisé que sur son serveur', () => {
    expect(customBotOnlyGuild({ slug: 'cb-123456789012345678' })).toBe('123456789012345678');
    expect(customBotOnlyGuild({ slug: 'kotbo' })).toBeNull();
    expect(customBotOnlyGuild({ slug: 'cb-abc' })).toBeNull();
  });

});
