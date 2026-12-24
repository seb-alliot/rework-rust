// `components/member_levels/xp_boosts.html`: the time zone its dates are read in,
// and the end offered first, 48 hours from now where the browser is.
const USUAL_HOURS = 48;

function local(date) {
  const shifted = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);
  return shifted.toISOString().slice(0, 16);
}

function fill(within) {
  for (const form of within.querySelectorAll('form[data-xp-boost]')) {
    const { zone, ends_at: end } = form.elements;
    zone.value = Intl.DateTimeFormat().resolvedOptions().timeZone;
    if (!end.value) end.value = local(new Date(Date.now() + USUAL_HOURS * 3_600_000));
  }
}

fill(document);
document.addEventListener('kotbo:added', ({ target }) => fill(target.parentElement ?? document));
