// A number that climbs to its value, slower as it gets there (`count_up.html`).
const LASTS = 700;

export function countUp(element, value) {
  if (value <= 0 || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    element.textContent = value;
    return;
  }
  const started = performance.now();
  requestAnimationFrame(function climb(now) {
    const progress = Math.min(1, Math.max(0, now - started) / LASTS);
    element.textContent = Math.round(value * (1 - (1 - progress) ** 3));
    if (progress < 1 && element.isConnected) requestAnimationFrame(climb);
  });
}
