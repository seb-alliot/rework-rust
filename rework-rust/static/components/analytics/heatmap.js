// The busy hours: [data-heatmap-switch="change"] shows the change since the
// period before in place of the period, [data-heatmap-switch="values"] writes
// the values in the slots.
const dressed = new WeakSet();

function dress(heatmap) {
  if (dressed.has(heatmap)) return;
  dressed.add(heatmap);
  for (const button of heatmap.querySelectorAll('[data-heatmap-switch]')) {
    button.addEventListener('click', () => {
      const isOn = button.getAttribute('aria-pressed') !== 'true';
      button.setAttribute('aria-pressed', String(isOn));
      if (button.dataset.heatmapSwitch === 'values') {
        heatmap.classList.toggle('heatmap--values', isOn);
        return;
      }
      for (const view of heatmap.querySelectorAll('[data-heatmap-view]')) {
        view.hidden = (view.dataset.heatmapView === 'change') !== isOn;
      }
    });
  }
}

const dressAll = (within) => within.querySelectorAll('[data-heatmap]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
