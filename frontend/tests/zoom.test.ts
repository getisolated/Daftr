import { describe, it, expect } from 'vitest';
import { ZOOM_MAX_PERCENT, ZOOM_MIN_PERCENT, nextZoomPercent } from '../src/app/core/utils/zoom.util';

describe('nextZoomPercent', () => {
  it('moves by one step', () => {
    expect(nextZoomPercent(100, 'in')).toBe(110);
    expect(nextZoomPercent(100, 'out')).toBe(90);
  });

  it('goes to the closest step from a value typed in the settings', () => {
    expect(nextZoomPercent(105, 'in')).toBe(110);
    expect(nextZoomPercent(105, 'out')).toBe(100);
  });

  it('stays within the bounds', () => {
    expect(nextZoomPercent(ZOOM_MAX_PERCENT, 'in')).toBe(ZOOM_MAX_PERCENT);
    expect(nextZoomPercent(ZOOM_MIN_PERCENT, 'out')).toBe(ZOOM_MIN_PERCENT);
  });

  it('visits every step both ways', () => {
    for (let zoom = ZOOM_MIN_PERCENT; zoom < ZOOM_MAX_PERCENT; zoom += 10) {
      expect(nextZoomPercent(zoom, 'in')).toBe(zoom + 10);
      expect(nextZoomPercent(zoom + 10, 'out')).toBe(zoom);
    }
  });
});
