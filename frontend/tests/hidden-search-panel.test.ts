import { afterEach, describe, it, expect, vi } from 'vitest';
import { hiddenSearchPanel } from '../src/app/shared/codemirror/hidden-search-panel';

describe('hiddenSearchPanel', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('is a top panel, so that it reserves no scroll margin below the text', () => {
    vi.stubGlobal('document', { createElement: () => ({ hidden: false }) });

    expect(hiddenSearchPanel().top).toBe(true);
    expect(hiddenSearchPanel().dom.hidden).toBe(true);
  });
});
