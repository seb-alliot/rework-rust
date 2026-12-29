import os from 'node:os';
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { isHomeWidgetAdminOnly } from '@kotbo/contracts';

import { guildRoute, send } from '../../hono/dashboard/kit.js';
const BYTES_PER_MB = 1024 * 1024;

/**
 * Un pourcentage CPU n'existe qu'entre deux relevés : on garde le précédent en
 * mémoire et on ne recalcule qu'au-delà d'une fenêtre assez large pour que le
 * ratio ne soit pas dominé par le bruit d'échantillonnage.
 */
const CPU_WINDOW_MS = 2_000;
let cpuSample: { at: number; usage: NodeJS.CpuUsage } | null = null;
let cpuPercent: number | null = null;

function readCpuPercent(): number | null {
  const now = Date.now();
  const usage = process.cpuUsage();
  const elapsedMs = cpuSample ? now - cpuSample.at : 0;

  if (cpuSample && elapsedMs >= CPU_WINDOW_MS) {
    const busyMs = (usage.user - cpuSample.usage.user + usage.system - cpuSample.usage.system) / 1000;
    const cores = Math.max(1, os.cpus().length);
    cpuPercent = Math.max(0, Math.min(100, Math.round((busyMs / (elapsedMs * cores)) * 100)));
  }

  if (!cpuSample || elapsedMs >= CPU_WINDOW_MS) {
    cpuSample = { at: now, usage };
  }

  return cpuPercent;
}

function buildHosting(client: Client) {
  const memory = process.memoryUsage();
  return {
    cpuPercent: readCpuPercent(),
    memoryUsedMb: Math.round(memory.rss / BYTES_PER_MB),
    memoryTotalMb: Math.round(os.totalmem() / BYTES_PER_MB),
    latencyMs: Math.max(0, Math.round(client.ws.ping || 0)),
    uptimeSeconds: Math.floor(process.uptime()),
  };
}

/** Le serveur Rust sert les autres blocs de l'accueil : seul l'état de ce processus se lit ici. */
export function createHomeWidgetsRouter(client: Client) {
  const router = new Hono();

  router.get('/api/dashboard/guilds/:guildId/home-widgets', ...guildRoute(client, { invalidateCache: false }), (c) => {
    const allowed = !isHomeWidgetAdminOnly('hosting') || c.var.effectiveAccess.canManageSettings;
    return send(c, allowed ? { hosting: buildHosting(client) } : {});
  });

  return router;
}
