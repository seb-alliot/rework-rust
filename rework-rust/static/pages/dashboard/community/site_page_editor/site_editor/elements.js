// What the `/` menu and the `+ Add` panel put on the page, and their settings.
import { NodeSelection, TextSelection } from 'kotbo/rich-editor';
import { isSiteModuleKey } from 'kotbo/site';
import { openAssetPicker } from '../asset_picker.js';
import { openNodeSettings } from '../node_settings.js';
import { toast } from '../notices.js';
import { uploadSiteAsset } from '../site_api.js';
import { MODULE_ICONS, moduleLabel, moduleSummary } from '../module_names.js';
import { buildSlashItems } from '../site_blocks.js';
import { siteErrorMessage } from '../texts.js';

export function addElements(site) {
  function setConfigRequest(request) {
    site.configRequest = request;
    if (!request) return;
    openNodeSettings(request, {
      catalog: site.catalog,
      pages: site.pages,
      onSave: saveNode,
      pickAsset: (onPick) => pickAsset(onPick),
      onClose: () => (site.configRequest = null),
    });
  }

  function pickAsset(onPick) {
    site.pickerCallback = onPick;
    openAssetPicker({
      mayDelete: site.canManageAssets,
      picked: (asset) => {
        site.pickerCallback?.(asset.url);
        site.pickerCallback = null;
      },
    });
  }

  function describeModule(key, config) {
    if (!isSiteModuleKey(key)) return { label: key, summary: '', icon: 'puzzle', available: true };
    const block = site.catalog?.blocks.find((each) => each.key === key);
    return { label: moduleLabel(key), summary: moduleSummary(key, config, site.catalog), icon: MODULE_ICONS[key], available: block?.available !== false };
  }

  function insertUploaded(file, at) {
    uploadSiteAsset(file)
      .then((asset) => {
        const chain = site.editor?.chain().focus();
        if (!chain) return;
        const image = { type: 'image', attrs: { src: asset.url, alt: '', caption: '', width: 'wide' } };
        (typeof at === 'number' ? chain.insertContentAt(at, image) : chain.insertContent(image)).run();
      })
      .catch((problem) => toast.error(siteErrorMessage(problem)));
  }

  /** What the `/` menu and the `+ Add` panel know how to put. */
  function elementItems() {
    return buildSlashItems({
      catalog: site.catalog,
      pickImage: (insertAt) => pickAsset(insertAt),
      pickVideo: (insert) => {
        site.videoCallback = insert;
        setConfigRequest({ type: 'video', pos: -1, attrs: { provider: 'youtube', videoId: '', caption: '' } });
      },
      configureAt: (type, pos, attrs) => setConfigRequest({ type, pos, attrs }),
    });
  }

  /**
   * Puts an element at the cursor. A whole section selected (just inserted, or
   * picked by its bar) is never replaced: the cursor first goes into its first
   * column.
   */
  function runElement(item) {
    if (!site.editor) return;
    const { selection, doc } = site.editor.state;
    if (selection instanceof NodeSelection) {
      site.editor.view.dispatch(site.editor.state.tr.setSelection(TextSelection.near(doc.resolve(Math.min(selection.from + 1, doc.content.size)))));
    }
    const at = site.editor.state.selection.from;
    item.run(site.editor, { from: at, to: at });
  }

  /** Opens the settings of the first `type` node of a section (gallery, video…). */
  function configureFirst(sectionPos, type) {
    const section = site.editor?.state.doc.nodeAt(sectionPos);
    if (!site.editor || !section) return;
    section.descendants((node, offset) => {
      if (site.configRequest || node.type.name !== type) return !site.configRequest;
      setConfigRequest({ type, pos: sectionPos + 1 + offset, attrs: { ...node.attrs } });
      return false;
    });
  }

  function saveNode(pos, attrs) {
    if (!site.editor) return;
    if (pos < 0 && site.videoCallback) {
      site.videoCallback(attrs);
      site.videoCallback = null;
      return;
    }
    site.editor.chain().command(({ tr }) => {
      const node = tr.doc.nodeAt(pos);
      if (!node) return false;
      tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs });
      return true;
    }).run();
  }

  Object.assign(site, {
    setConfigRequest, describeModule, insertUploaded, elementItems, runElement,
    configureFirst,
  });
}
