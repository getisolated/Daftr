import { describe, it, expect } from 'vitest';
import { EditorState } from '@codemirror/state';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { ensureSyntaxTree } from '@codemirror/language';
import { linkTargetAt, linkTargetAtCaret } from '../src/app/shared/codemirror/link-navigation';

function stateOf(doc: string): EditorState {
  const state = EditorState.create({ doc, extensions: [markdown({ base: markdownLanguage })] });
  ensureSyntaxTree(state, state.doc.length, 5000);
  return state;
}

describe('linkTargetAt', () => {
  const doc = 'see [the plan](Work/Roadmap) and [other](<My folder/Note>) or note://12 then https://x.io end';

  it('gives the target of a markdown link, from its label or from its target', () => {
    expect(linkTargetAt(stateOf(doc), doc.indexOf('plan'))).toBe('Work/Roadmap');
    expect(linkTargetAt(stateOf(doc), doc.indexOf('Roadmap'))).toBe('Work/Roadmap');
  });

  it('keeps the angle brackets of a target with spaces, for the resolver to unwrap', () => {
    expect(linkTargetAt(stateOf(doc), doc.indexOf('other'))).toBe('<My folder/Note>');
  });

  it('finds a note:// link written as plain text', () => {
    expect(linkTargetAt(stateOf(doc), doc.indexOf('note://12') + 3)).toBe('note://12');
  });

  it('finds a note://<uuid> link written as plain text, whole', () => {
    const uuid = '0B1C2D3E-4f50-4a6b-8c7d-9e0f1a2b3c4d';
    const text = `go note://${uuid} now`;

    expect(linkTargetAt(stateOf(text), text.indexOf('4f50'))).toBe(`note://${uuid}`);
  });

  it('finds a bare web address', () => {
    expect(linkTargetAt(stateOf(doc), doc.indexOf('https://x.io') + 4)).toBe('https://x.io');
  });

  it('gives nothing out of a link', () => {
    expect(linkTargetAt(stateOf(doc), doc.indexOf('and'))).toBeNull();
  });
});

describe('linkTargetAtCaret', () => {
  const doc = 'see note://12 end';
  const caret = (anchor: number, head = anchor): string | null =>
    linkTargetAtCaret(stateOf(doc).update({ selection: { anchor, head } }).state);

  it('gives the link the caret is in, or right after', () => {
    expect(caret(doc.indexOf('note') + 2)).toBe('note://12');
    expect(caret(doc.indexOf(' end'))).toBe('note://12');
  });

  it('gives nothing outside a link or with a selection', () => {
    expect(caret(1)).toBeNull();
    expect(caret(4, 9)).toBeNull();
  });
});
