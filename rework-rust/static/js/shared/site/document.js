// A site page's document: its limits, what a section may be, and the checks the
// server applies to it (`packages/shared/src/site/document.ts`, types removed).
export {
  EMPTY_SITE_DOCUMENT, SITE_DOCUMENT_LIMITS, SITE_TEXT_ALIGNS, SITE_CALLOUT_VARIANTS,
  SITE_BUTTON_VARIANTS, SITE_HIGHLIGHT_COLORS, SITE_VIDEO_PROVIDERS, SITE_IMAGE_WIDTHS,
  SITE_BANNER_TONES, SITE_GALLERY_LAYOUTS, SITE_SECTION_LIMITS, SITE_SECTION_LAYOUTS,
  SITE_SECTION_BACKGROUNDS, SITE_SECTION_GRADIENTS, SITE_SECTION_PADDINGS, SITE_SECTION_WIDTHS,
  SITE_SECTION_HEIGHTS, SITE_SECTION_ALIGNS, SITE_SECTION_ANIMATIONS, SITE_SECTION_VISIBILITY,
  SITE_SECTION_MAX_COLUMNS, SITE_SECTION_DEFAULTS,
} from './document/choices.js';
export {
  isDarkSiteColor, siteSectionPresentation, sectionLayoutFor, isSectionedDocument,
  sectionizeSiteDocument,
} from './document/sections.js';
export {
  sanitizeSiteHref, SITE_ASSET_PATH_PREFIX, sanitizeSiteImageSrc, parseSiteVideo,
} from './document/addresses.js';
export { normalizeSiteDocument } from './document/normalize.js';
export {
  foldSearchText, extractSiteDocumentText, headingAnchor, collectSiteHeadings, collectSiteModules,
  estimateReadingMinutes,
} from './document/reading.js';
