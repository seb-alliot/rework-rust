// `components/integrations/network_teams.html`: a grade that was refused goes back
// to the one the member has.
document.addEventListener('htmx:responseError', ({ target }) => {
  if (target.matches?.('.network-team__members form')) target.reset();
});
