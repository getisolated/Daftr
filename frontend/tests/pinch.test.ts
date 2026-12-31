import { describe, expect, it } from 'vitest';
import { PanZoom, Point, pinchView } from '../src/app/core/utils/pinch.util';

const world = (view: PanZoom, at: Point): Point => ({ x: (at.x - view.x) / view.k, y: (at.y - view.y) / view.k });

describe('pinchView', () => {
  const view = { x: 30, y: -10, k: 0.5 };

  it('zooms by the spread of the fingers and keeps what is between them in place', () => {
    const next = pinchView(view, [{ x: 100, y: 100 }, { x: 200, y: 100 }], [{ x: 50, y: 100 }, { x: 250, y: 100 }], 0.1, 4);

    expect(next.k).toBe(1);
    expect(world(next, { x: 150, y: 100 })).toEqual(world(view, { x: 150, y: 100 }));
  });

  it('pans when both fingers move together', () => {
    const next = pinchView(view, [{ x: 0, y: 0 }, { x: 100, y: 0 }], [{ x: 20, y: 40 }, { x: 120, y: 40 }], 0.1, 4);

    expect(next).toEqual({ x: 50, y: 30, k: 0.5 });
  });

  it('stays within the zoom limits, even with both fingers on the same point', () => {
    expect(pinchView(view, [{ x: 0, y: 0 }, { x: 10, y: 0 }], [{ x: 0, y: 0 }, { x: 900, y: 0 }], 0.1, 4).k).toBe(4);
    expect(pinchView(view, [{ x: 0, y: 0 }, { x: 900, y: 0 }], [{ x: 5, y: 5 }, { x: 5, y: 5 }], 0.1, 4).k).toBe(0.1);
  });
});
