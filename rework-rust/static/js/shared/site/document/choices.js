// What a page may hold, and the choices of each block.

export const EMPTY_SITE_DOCUMENT = { type: 'doc', content: [] };
export const SITE_DOCUMENT_LIMITS = {
  maxNodes: 6000,
  maxDepth: 16,
  maxTextLength: 20_000,
  maxAttrLength: 2000,
  maxTableColumns: 12,
};
export const SITE_TEXT_ALIGNS = ['left', 'center', 'right', 'justify'];
export const SITE_CALLOUT_VARIANTS = ['info', 'success', 'warning', 'danger', 'note'];
export const SITE_BUTTON_VARIANTS = ['primary', 'secondary', 'ghost'];
export const SITE_HIGHLIGHT_COLORS = ['accent', 'yellow', 'green', 'blue', 'pink', 'red'];
export const SITE_VIDEO_PROVIDERS = ['youtube', 'twitch', 'vimeo'];
export const SITE_IMAGE_WIDTHS = ['small', 'medium', 'wide', 'full'];
export const SITE_BANNER_TONES = ['surface', 'accent', 'dark'];
export const SITE_GALLERY_LAYOUTS = ['grid', 'carousel'];
export const SITE_SECTION_LIMITS = { galleryImages: 24 };
export const SITE_SECTION_LAYOUTS = ['1', '1-1', '2-1', '1-2', '1-1-1', '1-2-1', '1-1-1-1'];
export const SITE_SECTION_BACKGROUNDS = ['none', 'surface', 'accent', 'dark', 'color', 'image', 'gradient'];
export const SITE_SECTION_GRADIENTS = ['accent', 'sunset', 'ocean', 'forest', 'night', 'aurora'];
export const SITE_SECTION_PADDINGS = ['none', 'small', 'medium', 'large'];
export const SITE_SECTION_WIDTHS = ['contained', 'full', 'edge'];
export const SITE_SECTION_HEIGHTS = ['auto', 'tall', 'screen'];
export const SITE_SECTION_ALIGNS = ['top', 'center', 'bottom'];
export const SITE_SECTION_ANIMATIONS = ['none', 'fade', 'slide-up', 'zoom'];
export const SITE_SECTION_VISIBILITY = ['all', 'desktop', 'mobile'];
export const SITE_SECTION_MAX_COLUMNS = 4;
export const SITE_SECTION_DEFAULTS = {
  layout: '1',
  background: 'none',
  bgColor: '',
  bgImage: '',
  bgGradient: 'accent',
  overlay: 45,
  padding: 'medium',
  width: 'contained',
  height: 'auto',
  align: 'top',
  animation: 'none',
  visibleOn: 'all',
  anchor: '',
};
