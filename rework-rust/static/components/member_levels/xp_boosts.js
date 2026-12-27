// `components/member_levels/xp_boosts.html`: the time zone its dates are read in,
// the end offered first, 48 hours from now where the browser is, and its dates there.
import { writeDates } from 'kotbo/dates';

const USUAL_HOURS = 48;

function local(date) {
  const shifted = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);
  return shifted.toISOString().slice(0, 16);
}

function fill() {
  // The form is after that of the settings: its fields are elsewhere.
  const form = document.getElementById('xp-boost-new');
  if (!form) return;
  const { zone, ends_at: end } = form.elements;
  zone.value = Intl.DateTimeFormat().resolvedOptions().timeZone;
  if (end && !end.value) end.value = local(new Date(Date.now() + USUAL_HOURS * 3_600_000));
}

fill();
document.addEventListener('kotbo:added', ({ target }) => {
  fill();
  for (const boosts of (target.parentElement ?? document).querySelectorAll('.xp-boosts')) writeDates(boosts);
});
