export interface Point {
  x: number;
  y: number;
}

/** Pan (screen px) and zoom of a canvas: `screen = world * k + (x, y)`. */
export interface PanZoom extends Point {
  k: number;
}

function middle([a, b]: readonly [Point, Point]): Point {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
}

/** View once two fingers moved from `before` to `after`: what was between them stays between them. */
export function pinchView(
  view: PanZoom, before: readonly [Point, Point], after: readonly [Point, Point], minZoom: number, maxZoom: number,
): PanZoom {
  const distance = ([a, b]: readonly [Point, Point]): number => Math.max(Math.hypot(a.x - b.x, a.y - b.y), 1);
  const k = Math.min(Math.max(view.k * distance(after) / distance(before), minZoom), maxZoom);
  const from = middle(before);
  const to = middle(after);

  return { k, x: to.x - (from.x - view.x) / view.k * k, y: to.y - (from.y - view.y) / view.k * k };
}
