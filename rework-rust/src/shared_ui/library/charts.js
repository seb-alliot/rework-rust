// Graphiques Chart.js aux couleurs Kotbo. Charger Chart.js 4 avant ce fichier.
// Après injection de HTML (htmx, fetch…), appeler `kotboCharts(racine)`.
(() => {
  const PALETTE = [1, 2, 3, 4, 5, 6, 7, 8].map((n) => `var(--series-${n})`);
  const BAND = '__band__';
  const COLOR_KEYS = ['borderColor', 'backgroundColor', 'pointBackgroundColor', 'pointBorderColor', 'hoverBackgroundColor', 'hoverBorderColor'];
  const live = new Map();
  const locale = () => document.documentElement.lang || 'fr';
  const cssVar = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  let probe;

  function rgba(color, alpha) {
    probe ??= document.createElement('canvas').getContext('2d', { willReadFrequently: true });
    probe.clearRect(0, 0, 1, 1);
    probe.fillStyle = color;
    probe.fillRect(0, 0, 1, 1);
    const [r, g, b] = probe.getImageData(0, 0, 1, 1).data;
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  // Le canvas ne comprend pas `var()` : on résout avant de passer les couleurs à Chart.js.
  function resolve(value) {
    if (Array.isArray(value)) return value.map(resolve);
    if (typeof value !== 'string') return value;
    return value.replace(/var\((--[\w-]+)(?:,\s*([^)]+))?\)/g, (_, name, fallback) => cssVar(name) || fallback?.trim() || '#2a78d6');
  }
  const fade = (color, alpha) => rgba(resolve(color), alpha);

  function colorize(data, type) {
    const circular = type === 'doughnut' || type === 'pie';
    const datasets = (data.datasets || []).map((source, index) => {
      const set = { ...source };
      if (set.borderColor == null && set.backgroundColor == null) {
        if (circular) {
          set.backgroundColor = (set.data || []).map((_, i) => PALETTE[i % PALETTE.length]);
          set.borderWidth ??= 0;
        } else {
          const color = PALETTE[index % PALETTE.length];
          set.borderColor = color;
          set.backgroundColor = fade(color, type === 'bar' ? 0.8 : 0.12);
          set.pointBackgroundColor ??= color;
          if (type === 'bar') set.borderRadius ??= 4;
        }
      }
      for (const key of COLOR_KEYS) if (set[key] != null) set[key] = resolve(set[key]);
      return set;
    });
    return { ...data, datasets };
  }

  function baseOptions(circular) {
    const text = cssVar('--color-on-surface-variant');
    const grid = cssVar('--color-outline-variant');
    const ink = cssVar('--color-on-surface');
    const ticks = { color: text, font: { size: 11 } };
    return {
      responsive: true,
      maintainAspectRatio: false,
      interaction: { intersect: false, mode: 'index' },
      scales: circular ? {} : {
        x: { grid: { display: false }, ticks: { ...ticks, autoSkip: true, maxRotation: 0 } },
        y: { beginAtZero: true, border: { display: false }, grid: { color: grid, drawTicks: false }, ticks: { ...ticks, padding: 8, maxTicksLimit: 5 } },
      },
      plugins: {
        legend: { display: false, position: 'bottom', labels: { color: text, boxWidth: 10, boxHeight: 10, filter: (item) => item.text !== BAND } },
        tooltip: {
          backgroundColor: cssVar('--color-surface-container-lowest'),
          titleColor: ink,
          bodyColor: ink,
          borderColor: grid,
          borderWidth: 1,
          padding: 10,
          cornerRadius: 10,
          usePointStyle: true,
          filter: (item) => item.dataset.label !== BAND,
        },
      },
    };
  }

  // Les options passées par le template complètent celles par défaut, branche par branche.
  function merge(base, extra) {
    for (const [key, value] of Object.entries(extra || {})) {
      if (value && typeof value === 'object' && !Array.isArray(value)) base[key] = merge(base[key] || {}, value);
      else base[key] = value;
    }
    return base;
  }

  // Même composition des séries que `TimeSeriesChart.svelte`.
  function series({ labels, mode, main, previous, smoothed, projection, stacks }) {
    const line = (label, data, color, extra) => ({ type: 'line', label, data, borderColor: color, backgroundColor: color, borderWidth: 2, pointRadius: 0, pointHoverRadius: 4, fill: false, tension: 0.25, ...extra });
    const bar = (label, data, color, extra) => ({ type: 'bar', label, data, backgroundColor: color, hoverBackgroundColor: color, borderRadius: 4, borderSkipped: 'bottom', maxBarThickness: 28, ...extra });

    if (stacks.length) {
      return {
        labels,
        datasets: stacks.map((stack, i) => {
          const color = stack.color || PALETTE[i % PALETTE.length];
          if (mode === 'bar') return bar(stack.label, stack.values, color);
          if (mode !== 'stacked') return line(stack.label, stack.values, color);
          return line(stack.label, stack.values, color, { borderColor: 'var(--color-surface-container-low)', borderWidth: 1.5, backgroundColor: fade(color, 0.75), fill: true, pointBackgroundColor: color, stack: 'total' });
        }),
      };
    }
    if (!main.values) return { labels, datasets: [] };

    const color = main.color || PALETTE[0];
    const faded = Boolean(smoothed.values);
    const datasets = [
      mode === 'bar'
        ? bar(main.label, main.values, faded ? fade(color, 0.4) : color, { order: 3 })
        : line(main.label, main.values, faded ? fade(color, 0.4) : color, { borderWidth: faded ? 1.5 : 2, backgroundColor: fade(color, faded ? 0.04 : 0.12), fill: 'origin', spanGaps: true, order: 3 }),
    ];
    if (smoothed.values) datasets.push(line(smoothed.label, smoothed.values, color, { tension: 0.35, spanGaps: true, order: 2 }));
    if (previous.values) datasets.push(line(previous.label, previous.values, 'var(--series-neutral)', { borderDash: [5, 4], borderWidth: 1.5, order: 1 }));
    if (projection.values) {
      if (projection.low && projection.high) {
        const hidden = { borderColor: 'transparent', pointHoverRadius: 0, order: 5 };
        datasets.push(line(BAND, projection.low, 'transparent', hidden));
        datasets.push(line(BAND, projection.high, 'transparent', { ...hidden, backgroundColor: fade(color, 0.14), fill: '-1' }));
      }
      datasets.push(line(projection.label, projection.values, color, { borderDash: [4, 4], pointRadius: projection.low ? 0 : 3, order: 0 }));
    }
    return { labels, datasets };
  }

  // Repères verticaux : même dessin que `TimeSeriesChart.svelte`.
  const markerPlugin = (markers) => ({
    id: 'analyticsMarkers',
    afterDatasetsDraw(chart) {
      const { ctx, chartArea, scales } = chart;
      const ink = cssVar('--color-on-surface-variant') || '#71717a';
      const accent = cssVar('--color-primary') || '#6366f1';
      const surface = cssVar('--color-surface-container-low') || '#fff';
      const drawn = new Set();
      for (const marker of markers) {
        const x = scales.x.getPixelForValue(marker.index);
        if (!Number.isFinite(x) || x < chartArea.left - 1 || x > chartArea.right + 1) continue;
        const note = marker.tone === 'note';
        const key = `${marker.index}:${note ? 'n' : 'a'}`;
        if (drawn.has(key)) continue;
        drawn.add(key);
        const color = note ? accent : ink;
        ctx.save();
        ctx.globalAlpha = 0.45;
        ctx.strokeStyle = color;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(x, chartArea.top + 8);
        ctx.lineTo(x, chartArea.bottom);
        ctx.stroke();
        ctx.globalAlpha = 1;
        ctx.fillStyle = color;
        ctx.strokeStyle = surface;
        ctx.lineWidth = 2;
        const y = chartArea.top + (note ? 4 : 14);
        ctx.beginPath();
        if (note) {
          ctx.arc(x, y, 4, 0, Math.PI * 2);
        } else {
          const tip = marker.tone === 'up' ? -1 : 1;
          ctx.moveTo(x, y + 5 * tip);
          ctx.lineTo(x + 5, y - 4 * tip);
          ctx.lineTo(x - 5, y - 4 * tip);
          ctx.closePath();
        }
        ctx.stroke();
        ctx.fill();
        ctx.restore();
      }
    },
  });

  function config(canvas) {
    if (canvas.dataset.kotboSeries) {
      const spec = JSON.parse(canvas.dataset.kotboSeries);
      const data = series(spec);
      const format = (v) => `${v.toLocaleString(locale())}${spec.unit ? ` ${spec.unit}` : ''}`;
      const options = baseOptions(false);
      options.scales.y.stacked = spec.mode === 'stacked';
      options.scales.y.ticks.callback = format;
      options.scales.x.ticks.maxTicksLimit = 8;
      options.plugins.legend.display = data.datasets.filter((set) => set.label !== BAND).length > 1;
      const markers = spec.markers || [];
      options.plugins.tooltip.filter = (item) => item.dataset.label !== BAND && item.parsed.y !== null;
      options.plugins.tooltip.callbacks = {
        label: (item) => ` ${item.dataset.label} : ${format(item.parsed.y)}`,
        footer: (items) => markers.filter((marker) => marker.index === items[0]?.dataIndex).map((marker) => marker.text),
      };
      options.onClick = (_, elements, chart) => {
        const index = elements[0]?.index ?? chart.tooltip?.dataPoints?.[0]?.dataIndex;
        if (typeof index !== 'number') return;
        chart.canvas.dispatchEvent(new CustomEvent('kotbo:chart-select', { bubbles: true, detail: { index, label: spec.labels[index] } }));
      };
      return { type: spec.mode === 'bar' ? 'bar' : 'line', data: colorize(data, 'line'), options, plugins: [markerPlugin(markers)] };
    }
    const spec = JSON.parse(canvas.dataset.kotboChart);
    const circular = spec.type === 'doughnut' || spec.type === 'pie';
    return { type: spec.type, data: colorize(spec.data, spec.type), options: merge(baseOptions(circular), spec.options) };
  }

  function draw(canvas) {
    live.get(canvas)?.destroy();
    live.set(canvas, new Chart(canvas, config(canvas)));
  }

  window.kotboCharts = (root = document) => {
    // Les cartes d'analyse créent leur canvas elles-mêmes (`analytics.js`).
    window.kotboAnalytics?.(root);
    for (const [canvas, chart] of live) {
      if (!canvas.isConnected) {
        chart.destroy();
        live.delete(canvas);
      }
    }
    for (const canvas of root.querySelectorAll('[data-kotbo-chart], [data-kotbo-series]')) if (!live.has(canvas)) draw(canvas);
  };

  // Changement de thème : les couleurs sont figées dans le canvas, on redessine.
  const redraw = () => live.forEach((_, canvas) => draw(canvas));
  new MutationObserver(redraw).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme'] });
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', redraw);

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => window.kotboCharts());
  else window.kotboCharts();
})();
