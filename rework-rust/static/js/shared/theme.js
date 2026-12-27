// The looks the member picked in their preferences, kept by the browser under
// the keys of the Svelte dashboard: theme, accent color, compact mode,
// animations. Dark without a theme. Loaded before the styles; the preferences
// page reads `kotboLooks`.
(() => {
  const SURFACES = [
    '--background', '--surface', '--on-background', '--on-surface',
    '--surface-container-lowest', '--surface-container-low', '--surface-container',
    '--surface-container-high', '--surface-container-highest', '--on-surface-variant',
    '--outline', '--outline-variant', '--surface-hover', '--surface-selection',
  ];
  const ACCENT_VARS = [
    '--primary-color', '--on-primary-color', '--primary-container-color', '--on-primary-container-color',
    '--secondary-color', '--secondary-container-color', '--on-secondary-container-color',
    '--tertiary-color', '--tertiary-container-color', '--on-tertiary-container-color',
  ];

  /** `surfaces`: in the order of `SURFACES`; none for the styles' own. `ofWinter`: the
   * accent of a theme offered in winter only, instead of the one picked. */
  const preset = (mode, preview, surfaces, ofWinter) => ({ mode, preview, surfaces, ofWinter });
  const PRESETS = {
    light: preset('light', ['#fcfbf8', '#efede7', '#491d11']),
    dark: preset('dark', ['#0f0f0f', '#1c1c1c', '#e4e4e4']),
    midnight: preset('dark', ['#0b1120', '#131c31', '#e2e8f0'], [
      '#0b1120', '#0b1120', '#e2e8f0', '#e2e8f0', '#0f1729', '#0d1322', '#131c31', '#1e293b', '#334155', '#94a3b8',
      '#64748b', '#1e293b', 'rgba(148, 163, 184, 0.06)', 'rgba(96, 165, 250, 0.1)',
    ]),
    nord: preset('dark', ['#2e3440', '#3b4252', '#eceff4'], [
      '#2e3440', '#2e3440', '#eceff4', '#eceff4', '#2e3440', '#2e3440', '#3b4252', '#434c5e', '#4c566a', '#d8dee9',
      '#4c566a', '#3b4252', 'rgba(216, 222, 233, 0.05)', 'rgba(136, 192, 208, 0.1)',
    ]),
    sunset: preset('dark', ['#1a1014', '#261a1f', '#fde8d8'], [
      '#1a1014', '#1a1014', '#fde8d8', '#fde8d8', '#1f141a', '#1c1117', '#261a1f', '#362428', '#4a3035', '#c4a0a8',
      '#8b6b72', '#362428', 'rgba(253, 186, 116, 0.06)', 'rgba(251, 146, 60, 0.1)',
    ]),
    forest: preset('dark', ['#0c1a14', '#14261c', '#d1fae5'], [
      '#0c1a14', '#0c1a14', '#d1fae5', '#d1fae5', '#0f1f18', '#0e1c16', '#14261c', '#1c3327', '#2d4a3a', '#86c4a5',
      '#4a7a64', '#1c3327', 'rgba(52, 211, 153, 0.06)', 'rgba(52, 211, 153, 0.1)',
    ]),
    amoled: preset('dark', ['#000000', '#0a0a0a', '#ffffff'], [
      '#000000', '#000000', '#ffffff', '#ffffff', '#0a0a0a', '#050505', '#111111', '#1a1a1a', '#2a2a2a', '#a3a3a3',
      '#525252', '#1a1a1a', 'rgba(255, 255, 255, 0.04)', 'rgba(129, 140, 248, 0.08)',
    ]),
    lavender: preset('light', ['#faf5ff', '#f3e8ff', '#3b0764'], [
      '#faf5ff', '#faf5ff', '#1e1b2e', '#1e1b2e', '#ffffff', '#f5f0ff', '#ede5ff', '#ddd4f0', '#cdc4e0', '#6b5f80',
      '#8e82a3', '#ddd4f0', 'rgba(124, 58, 237, 0.04)', 'rgba(124, 58, 237, 0.08)',
    ]),
    ocean: preset('light', ['#f0f9ff', '#e0f2fe', '#0c4a6e'], [
      '#f0f9ff', '#f0f9ff', '#0c4a6e', '#0c4a6e', '#ffffff', '#ecfeff', '#e0f2fe', '#bae6fd', '#7dd3fc', '#475569',
      '#64748b', '#bae6fd', 'rgba(2, 132, 199, 0.04)', 'rgba(2, 132, 199, 0.08)',
    ]),
    christmas: preset('dark', ['#0d1f17', '#1a3629', '#f3efe6'], [
      '#0d1f17', '#0d1f17', '#f3efe6', '#f3efe6', '#091811', '#11261c', '#132a20', '#1a3629', '#224434', '#b9c7bd',
      '#5f7a6b', '#2c4a3b', 'rgba(255, 255, 255, 0.04)', 'rgba(224, 176, 48, 0.10)',
    ], ['#ef5350', '#3b0a0a', '#7f1d1d', '#fecaca', '#e0b030', '#5c4410', '#fdecc0', '#66bb6a', '#1b4d2b', '#c8e6c9']),
    snow: preset('light', ['#f7fafc', '#e8f0f5', '#1b2a33'], [
      '#f7fafc', '#f7fafc', '#1b2a33', '#1b2a33', '#ffffff', '#f1f6f9', '#e8f0f5', '#d6e3ec', '#c3d4e0', '#4a5d6a',
      '#768a98', '#c9d8e2', 'rgba(198, 40, 40, 0.04)', 'rgba(46, 125, 50, 0.08)',
    ], ['#c62828', '#ffffff', '#ffebee', '#7f1d1d', '#2e7d32', '#c8e6c9', '#1b5e20', '#a16207', '#fef3c7', '#713f12']),
  };

  /** `light` and `dark`: in the order of `ACCENT_VARS`. */
  const ACCENTS = {
    violet: {
      hex: '#8b5cf6',
      light: ['#7c3aed', '#ffffff', '#ede9fe', '#4c1d95', '#8b5cf6', '#ddd6fe', '#5b21b6', '#a78bfa', '#ede9fe', '#6d28d9'],
      dark: ['#a78bfa', '#2e1065', '#3b0f8a', '#ddd6fe', '#c4b5fd', '#4c1d95', '#ede9fe', '#c084fc', '#581c87', '#f3e8ff'],
    },
    blue: {
      hex: '#3b82f6',
      light: ['#2563eb', '#ffffff', '#dbeafe', '#1e3a5f', '#3b82f6', '#bfdbfe', '#1e40af', '#60a5fa', '#dbeafe', '#1d4ed8'],
      dark: ['#60a5fa', '#1e3a5f', '#1e3a8a', '#bfdbfe', '#93c5fd', '#1e40af', '#dbeafe', '#7dd3fc', '#0c4a6e', '#e0f2fe'],
    },
    green: {
      hex: '#10b981',
      light: ['#059669', '#ffffff', '#d1fae5', '#064e3b', '#10b981', '#a7f3d0', '#065f46', '#34d399', '#d1fae5', '#047857'],
      dark: ['#34d399', '#064e3b', '#065f46', '#a7f3d0', '#6ee7b7', '#047857', '#d1fae5', '#5eead4', '#134e4a', '#ccfbf1'],
    },
    rose: {
      hex: '#f43f5e',
      light: ['#e11d48', '#ffffff', '#ffe4e6', '#881337', '#f43f5e', '#fecdd3', '#9f1239', '#fb7185', '#ffe4e6', '#be123c'],
      dark: ['#fb7185', '#881337', '#9f1239', '#fecdd3', '#fda4af', '#be123c', '#ffe4e6', '#f9a8d4', '#831843', '#fce7f3'],
    },
    orange: {
      hex: '#f97316',
      light: ['#ea580c', '#ffffff', '#ffedd5', '#7c2d12', '#f97316', '#fed7aa', '#9a3412', '#fb923c', '#ffedd5', '#c2410c'],
      dark: ['#fb923c', '#431407', '#7c2d12', '#fed7aa', '#fdba74', '#9a3412', '#ffedd5', '#fbbf24', '#713f12', '#fef3c7'],
    },
    cyan: {
      hex: '#06b6d4',
      light: ['#0891b2', '#ffffff', '#cffafe', '#164e63', '#06b6d4', '#a5f3fc', '#155e75', '#22d3ee', '#cffafe', '#0e7490'],
      dark: ['#22d3ee', '#164e63', '#155e75', '#a5f3fc', '#67e8f9', '#0e7490', '#cffafe', '#5eead4', '#134e4a', '#ccfbf1'],
    },
  };

  const CUSTOM = { background: '#09090b', surface: '#1c1c1f', text: '#fafafa', surfaceContainer: '#27272a', mode: 'dark' };

  /** What the browser keeps under `key`, `{}` when it is absent or damaged. */
  function kept(key) {
    try {
      const value = JSON.parse(localStorage.getItem(key) || '{}');
      return value && typeof value === 'object' ? value : {};
    } catch {
      return {};
    }
  }

  /** The winter of `seasonal_skin.js`. */
  function isWinter() {
    const now = new Date();
    const month = now.getUTCMonth() + 1;
    return month === 12 || (month === 1 && now.getUTCDate() <= 6);
  }

  const isOffered = (id) => !PRESETS[id]?.ofWinter || isWinter();

  /** Out of its season, a theme gives way to the usual one of its mode. */
  function themeId() {
    let id = null;
    try {
      id = localStorage.getItem('kotbo_theme');
    } catch {
      // Storage refused: the default theme.
    }
    if (id === 'custom') return id;
    if (!PRESETS[id]) return 'dark';
    return isOffered(id) ? id : PRESETS[id].mode;
  }

  const customColors = () => ({ ...CUSTOM, ...kept('kotbo_custom_theme') });

  /** `hex` brought towards white by `amount`, or towards black when it is negative. */
  function mixed(hex, amount) {
    const parts = /^#?([a-f\d]{2})([a-f\d]{2})([a-f\d]{2})$/i.exec(hex);
    if (!parts) return hex;
    const channel = (part) => {
      const value = parseInt(part, 16);
      const next = amount > 0 ? value + (255 - value) * amount : value * (1 + amount);
      return Math.max(0, Math.min(255, Math.round(next))).toString(16).padStart(2, '0');
    };
    return `#${channel(parts[1])}${channel(parts[2])}${channel(parts[3])}`;
  }

  /** The surfaces of a custom theme, in the order of `SURFACES`. */
  function customSurfaces(colors) {
    const isDark = colors.mode === 'dark';
    const way = isDark ? 1 : -1;
    return [
      colors.background, colors.background, colors.text, colors.text,
      isDark ? mixed(colors.background, 0.04) : '#ffffff',
      mixed(colors.background, 0.02 * way),
      colors.surfaceContainer,
      mixed(colors.surfaceContainer, 0.15 * way),
      mixed(colors.surfaceContainer, 0.35 * way),
      mixed(colors.text, -0.35 * way),
      mixed(colors.background, 0.25 * way),
      mixed(colors.background, 0.1 * way),
      isDark ? 'rgba(255,255,255,0.04)' : 'rgba(0,0,0,0.03)',
      isDark ? 'rgba(129,140,248,0.08)' : 'rgba(99,102,241,0.06)',
    ];
  }

  /** The same by name, for the page that judges them. */
  const customVars = (colors) => Object.fromEntries(customSurfaces(colors).map((color, index) => [SURFACES[index], color]));

  function modeOf(id) {
    return id === 'custom' ? customColors().mode : PRESETS[id]?.mode ?? 'dark';
  }

  function apply() {
    const root = document.documentElement;
    const id = themeId();
    const mode = modeOf(id) === 'light' ? 'light' : 'dark';
    root.classList.toggle('dark', mode === 'dark');
    root.classList.toggle('light', mode === 'light');
    root.dataset.theme = id;

    const surfaces = id === 'custom' ? customSurfaces(customColors()) : PRESETS[id].surfaces;
    SURFACES.forEach((name, index) => {
      if (surfaces) root.style.setProperty(name, surfaces[index]);
      else root.style.removeProperty(name);
    });

    // Without saved preferences, the styles keep their own accent.
    const preferences = kept('kotbo_prefs');
    const accent = PRESETS[id]?.ofWinter ?? ACCENTS[preferences.accentColor]?.[mode];
    ACCENT_VARS.forEach((name, index) => {
      if (accent) root.style.setProperty(name, accent[index]);
      else root.style.removeProperty(name);
    });

    root.classList.toggle('no-animations', preferences.animationsEnabled === false);
    root.classList.toggle('compact-ui', preferences.compactMode === true);
    root.classList.toggle('no-seasonal-skin', preferences.seasonalSkin === false);
    if (preferences.sidebarBehavior) root.dataset.sidebarBehavior = preferences.sidebarBehavior;
    if (preferences.dateFormat) root.dataset.dateFormat = preferences.dateFormat;
  }

  // The gesture bar of Android is thin: `dashboard.css` leaves less room under the tabs.
  if (/Android/i.test(navigator.userAgent)) document.documentElement.classList.add('android');

  window.kotboLooks = { PRESETS, ACCENTS, apply, kept, themeId, modeOf, isOffered, customColors, customVars };
  apply();
})();
