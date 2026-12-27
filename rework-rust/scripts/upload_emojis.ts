/**
 * Ajoute à l'application Discord les emojis de `media/emojis` qu'elle n'a pas encore.
 *
 * À lancer une fois par application, puis redémarrer le bot, qui les lit au démarrage.
 * Relancé, il ne renvoie rien : seuls les noms absents partent.
 *
 *   bun --env-file=rework-rust/.env rework-rust/scripts/upload_emojis.ts            (depuis la racine)
 *   bun --env-file=rework-rust/.env rework-rust/scripts/upload_emojis.ts --dry-run  (liste sans envoyer)
 */
import { readdir } from 'node:fs/promises';
import { join } from 'node:path';

const FOLDER = join(import.meta.dir, '..', 'media', 'emojis');
const API = 'https://discord.com/api/v10';
const isDryRun = process.argv.includes('--dry-run');

const token = process.env.DISCORD_TOKEN;
if (!token) throw new Error('DISCORD_TOKEN est absent : passer le .env du bot avec --env-file.');

/** Attend quand Discord le demande (429), et rend le corps de la réponse. */
async function discord<T>(method: string, path: string, body?: unknown): Promise<T> {
  for (;;) {
    const response = await fetch(`${API}${path}`, {
      method,
      headers: { Authorization: `Bot ${token}`, 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    if (response.status === 429) {
      const { retry_after } = (await response.json()) as { retry_after: number };
      await Bun.sleep(retry_after * 1000 + 100);
      continue;
    }
    if (!response.ok) throw new Error(`${method} ${path} : ${response.status} ${await response.text()}`);
    return (await response.json()) as T;
  }
}

const { id, name: application } = await discord<{ id: string; name: string }>('GET', '/applications/@me');
const { items } = await discord<{ items: Array<{ name: string }> }>('GET', `/applications/${id}/emojis`);
const known = new Set(items.map((emoji) => emoji.name));

const names = (await readdir(FOLDER)).filter((file) => file.endsWith('.png')).map((file) => file.slice(0, -4)).sort();
const missing = names.filter((name) => !known.has(name));
console.log(`${application} : ${known.size} emoji(s) présent(s), ${missing.length} à ajouter sur ${names.length}.`);

if (!isDryRun) {
  let failed = 0;
  for (const name of missing) {
    const image = Buffer.from(await Bun.file(join(FOLDER, `${name}.png`)).arrayBuffer()).toString('base64');
    try {
      await discord('POST', `/applications/${id}/emojis`, { name, image: `data:image/png;base64,${image}` });
    } catch (error) {
      failed += 1;
      console.error(`${name} : ${error instanceof Error ? error.message : error}`);
    }
  }
  console.log(`${missing.length - failed} emoji(s) ajouté(s), ${failed} en échec.`);
  if (failed) process.exitCode = 1;
}
