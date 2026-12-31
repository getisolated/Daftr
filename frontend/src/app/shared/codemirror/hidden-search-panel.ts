import { Panel } from '@codemirror/view';

/**
 * CodeMirror's search needs a panel to keep its matches highlighted: an empty, hidden one (the find panel is the UI).
 * It must be a top panel: CodeMirror keeps the caret clear of the panels by measuring them, and a hidden element
 * measures at 0. Below the text, that reserved the whole editor height: every keystroke pushed the caret above the view.
 */
export function hiddenSearchPanel(): Panel {
  const dom = document.createElement('div');
  dom.hidden = true;
  return { dom, top: true };
}
