// Everything the site page editor takes from TipTap, ProseMirror and Yjs,
// built into one file so the page shares a single copy of each.
// Rebuild after an update of these packages, from `rework-rust/`:
// bun build static/js/vendor/rich_editor_entry.js --outfile static/js/vendor/rich_editor.js --format esm --target browser --minify
export { Editor, Extension, Mark, Node, mergeAttributes } from '@tiptap/core';
export { NodeSelection, Plugin, PluginKey, TextSelection } from '@tiptap/pm/state';
export { Fragment } from '@tiptap/pm/model';
export { Decoration, DecorationSet } from '@tiptap/pm/view';
export { default as StarterKit } from '@tiptap/starter-kit';
export { TableKit } from '@tiptap/extension-table';
export { TaskItem, TaskList } from '@tiptap/extension-list';
export { Subscript } from '@tiptap/extension-subscript';
export { Superscript } from '@tiptap/extension-superscript';
export { TextAlign } from '@tiptap/extension-text-align';
export { Placeholder } from '@tiptap/extensions';
export { BubbleMenu } from '@tiptap/extension-bubble-menu';
export { Collaboration } from '@tiptap/extension-collaboration';
export { CollaborationCaret } from '@tiptap/extension-collaboration-caret';
export { Suggestion } from '@tiptap/suggestion';
export { WebsocketProvider } from 'y-websocket';
export * as Y from 'yjs';
