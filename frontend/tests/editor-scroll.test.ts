import { describe, it, expect } from 'vitest';
import { EditorState, Transaction, TransactionSpec } from '@codemirror/state';
import { keepCaretInView } from '../src/app/shared/codemirror/keep-caret-in-view';
import { reloadTransaction } from '../src/app/shared/codemirror/remote-changes';
import { ScrollLead } from '../src/app/core/utils/scroll-lead.util';

function scrollEffects(spec: TransactionSpec): number {
  const state = EditorState.create({ doc: 'ab\ncd', selection: { anchor: 2 }, extensions: [keepCaretInView] });
  return state.update(spec).effects.length;
}

describe('keepCaretInView', () => {
  it('scrolls to the caret after an edit dispatched without asking for it', () => {
    expect(scrollEffects({ changes: { from: 2, insert: '\n  \n' }, selection: { anchor: 5 } })).toBe(1);
    expect(scrollEffects({ changes: { from: 2, insert: 'x' }, userEvent: 'input' })).toBe(1);
  });

  it('leaves the view alone for an edit that does not move the caret', () => {
    expect(scrollEffects({ changes: { from: 4, insert: 'x' } })).toBe(0);
  });

  it('leaves the view alone for a change from elsewhere, and adds nothing when already asked for', () => {
    expect(scrollEffects({ changes: { from: 0, insert: 'x' }, selection: { anchor: 0 }, annotations: Transaction.remote.of(true) })).toBe(0);
    expect(scrollEffects({ changes: { from: 2, insert: 'x' }, userEvent: 'input', scrollIntoView: true })).toBe(0);
    expect(scrollEffects({ selection: { anchor: 0 } })).toBe(0);
  });
});

describe('reloadTransaction', () => {
  const state = EditorState.create({ doc: 'one\ntwo\nthree\n', selection: { anchor: 8 } });

  it('keeps the cursor in place when the file changed elsewhere', () => {
    const next = state.update(reloadTransaction(state, 'zero\none\ntwo\nthree\n')!).state;

    expect(next.doc.toString()).toBe('zero\none\ntwo\nthree\n');
    expect(next.selection.main.head).toBe(13);
  });

  it('applies nothing for the same text with CRLF line breaks', () => {
    expect(reloadTransaction(state, 'one\r\ntwo\r\nthree\r\n')).toBeNull();
  });
});

describe('ScrollLead', () => {
  it('only follows the scrolls made by the user, until the app renders or scrolls again', () => {
    const lead = new ScrollLead();
    expect(lead.isUserScroll()).toBe(false);

    lead.take();
    expect(lead.isUserScroll()).toBe(true);

    lead.release();
    expect(lead.isUserScroll()).toBe(false);
  });
});
