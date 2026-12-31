import { EditorState, Extension, Transaction } from '@codemirror/state';
import { EditorView } from '@codemirror/view';

/**
 * Brings the view back to the caret after every edit of the user. CodeMirror asks for it for the typed text and its own
 * commands, not for the app's dispatches (slash and formatting commands, Enter between brackets of a code block).
 */
export const keepCaretInView: Extension = EditorState.transactionExtender.of(tr => {
  // Already asked for, or a change from elsewhere (disk, other device); a replace centers its next match itself
  if (!tr.docChanged || tr.scrollIntoView || tr.annotation(Transaction.remote) || tr.isUserEvent('input.replace')) {
    return null;
  }

  // Without a user event, only an edit that moves the caret counts (a checkbox clicked far from it must not scroll)
  const typed = tr.isUserEvent('input') || tr.isUserEvent('delete');

  if (!typed && tr.newSelection.eq(tr.startState.selection.map(tr.changes))) {
    return null;
  }

  return { effects: EditorView.scrollIntoView(tr.newSelection.main.head) };
});
