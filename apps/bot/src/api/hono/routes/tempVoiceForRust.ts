import type { Context, Hono } from 'hono';
import {
  rendreEtatPng,
  type DispositionImage,
  type TeinteImage,
  type ValeurEtat,
} from '../../../services/features/tempVoicePanelImage.js';

type ReadJson = (c: Context) => Promise<Record<string, unknown>>;

const DISPOSITIONS: readonly DispositionImage[] = ['GRID3', 'GRID2', 'TABLE', 'CARDS'];
const TEINTES: readonly TeinteImage[] = ['NEUTRAL', 'DARK', 'LIGHT'];

/** La carte en montre sept : au-delà, l'appel ne vient pas du panneau. */
const VALEURS_MAX = 25;

/** Le nom devient un chemin de fichier : rien d'autre que nos icônes. */
const ICONE = /^ktb_[a-z_]+$/;

function lireValeur(brute: unknown): ValeurEtat | null {
  const { label, value, icon } = (brute ?? {}) as Record<string, unknown>;
  if (typeof label !== 'string' || typeof value !== 'string' || typeof icon !== 'string' || !ICONE.test(icon)) return null;
  return { libelle: label, valeur: value, icone: icon };
}

/** Ce que les vocaux temporaires, passés en Rust, demandent encore à ce processus. */
export function registerTempVoiceRoutes(router: Hono, readJson: ReadJson): void {
  // { values: [{ label, value, icon }], layout, colours } : la carte d'état en PNG.
  router.post('/api/internal/temp-voice/panel-image', async (c) => {
    const { values, layout, colours } = await readJson(c);
    const disposition = DISPOSITIONS.find((connue) => connue === layout);
    const teinte = TEINTES.find((connue) => connue === colours);
    const valeurs = Array.isArray(values) && values.length <= VALEURS_MAX ? values.map(lireValeur) : [];
    const lisibles = valeurs.filter((valeur): valeur is ValeurEtat => valeur !== null);
    if (!disposition || !teinte || lisibles.length === 0 || lisibles.length !== valeurs.length) {
      return c.json({ error: 'Image illisible.' }, 400);
    }
    const png = await rendreEtatPng(lisibles, disposition, teinte);
    return c.body(new Uint8Array(png), 200, { 'Content-Type': 'image/png' });
  });
}
