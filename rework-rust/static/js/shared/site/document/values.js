// A value of a document, read whatever it is.
import { SITE_DOCUMENT_LIMITS } from './choices.js';

export function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
export function str(value, max = SITE_DOCUMENT_LIMITS.maxAttrLength) {
  return typeof value === 'string' ? value.slice(0, max) : '';
}
export function oneOf(value, allowed, fallback) {
  return typeof value === 'string' && allowed.includes(value) ? value : fallback;
}
export function int(value, min, max, fallback) {
  const n = typeof value === 'number' ? value : typeof value === 'string' ? Number(value) : NaN;
  if (!Number.isFinite(n))
    return fallback;
  return Math.min(max, Math.max(min, Math.round(n)));
}
export function safeParse(value) {
  try {
    return JSON.parse(value);
  }
  catch {
    return null;
  }
}
