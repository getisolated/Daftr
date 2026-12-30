import { describe, expect, it } from 'vitest';
import { swipeCompletes, swipeIntent } from '../src/app/core/utils/swipe.util';

describe('swipeIntent', () => {
  it('waits for a real move', () => {
    expect(swipeIntent(4, 3, 50)).toBe('pending');
  });

  it('reads a sideways move as a swipe, either way', () => {
    expect(swipeIntent(20, 5, 80)).toBe('swipe');
    expect(swipeIntent(-20, 5, 80)).toBe('swipe');
  });

  it('leaves the scroll and the diagonal moves to the page', () => {
    expect(swipeIntent(3, 30, 80)).toBe('none');
    expect(swipeIntent(20, 18, 80)).toBe('none');
  });

  it('leaves a long press alone (menu, text selection)', () => {
    expect(swipeIntent(1, 1, 500)).toBe('none');
    expect(swipeIntent(40, 2, 500)).toBe('none');
  });
});

describe('swipeCompletes', () => {
  it('goes through past half the size', () => {
    expect(swipeCompletes(160, 0, 300)).toBe(true);
    expect(swipeCompletes(-160, 0, 300)).toBe(true);
    expect(swipeCompletes(100, 0, 300)).toBe(false);
  });

  it('goes through when flicked, not when flicked back', () => {
    expect(swipeCompletes(40, 0.8, 300)).toBe(true);
    expect(swipeCompletes(200, -0.8, 300)).toBe(false);
  });
});
