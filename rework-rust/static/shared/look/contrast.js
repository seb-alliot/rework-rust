// How far apart two colors are, as WCAG counts it.

/** How bright `#rrggbb` is. */
function luminance(code) {
  const [red, green, blue] = [1, 3, 5].map((at) => {
    const share = parseInt(code.slice(at, at + 2), 16) / 255;
    return share <= 0.03928 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** From 1, the same, to 21, black on white. */
export function contrast(one, other) {
  const [darker, lighter] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (lighter + 0.05) / (darker + 0.05);
}
