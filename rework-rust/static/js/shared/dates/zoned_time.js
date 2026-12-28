// The instants of times written somewhere else than where the browser is: the
// server's zone, or a meeting's own.
const clocks = new Map();

function clockOf(zone) {
  if (!clocks.has(zone)) {
    clocks.set(zone, new Intl.DateTimeFormat('en-US', {
      timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric',
    }));
  }
  return clocks.get(zone);
}

/** What a clock of `zone` shows at `instant`, counted as if it were UTC. */
function shownIn(zone, instant) {
  const { year, month, day, hour, minute, second } = Object.fromEntries(clockOf(zone).formatToParts(instant).map(({ type, value }) => [type, Number(value)]));
  return Date.UTC(year, month - 1, day, hour, minute, second);
}

/** `2026-12-21T18:30`: what a clock of `zone` shows at `instant`. */
export const writtenIn = (zone, instant) => new Date(shownIn(zone, instant)).toISOString().slice(0, 16);

/** The instant of `2026-12-21T18:30` in `zone`; where the browser is without one. */
export function instantIn(zone, written) {
  if (!zone) return new Date(written);
  const wanted = Date.parse(`${written.length > 10 ? written : `${written}T00:00`}Z`);
  let instant = wanted;
  // The second turn is for a change of time in between.
  for (let turn = 0; turn < 2; turn += 1) instant += wanted - shownIn(zone, instant);
  return new Date(instant);
}
