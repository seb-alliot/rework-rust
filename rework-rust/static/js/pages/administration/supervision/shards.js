// `/admin/shards` (`pages/administration/shards.html`): the number of shards is
// asked for only when it is fixed.
document.addEventListener('change', ({ target }) => {
  if (target.id === 'shard-mode') document.getElementById('shard-count').disabled = target.value !== 'fixed';
});
