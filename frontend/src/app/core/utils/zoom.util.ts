/** Bounds of the `zoomPercent` setting: the main process clamps to the same ones (see `domain::settings`). */
export const ZOOM_MIN_PERCENT = 50;
export const ZOOM_MAX_PERCENT = 200;
export const ZOOM_STEP_PERCENT = 10;

/** Next zoom level in the given direction: the closest multiple of the step, within the bounds. */
export function nextZoomPercent(current: number, direction: 'in' | 'out'): number {
  const steps = current / ZOOM_STEP_PERCENT;
  const next = direction === 'in' ? Math.floor(steps) + 1 : Math.ceil(steps) - 1;
  return Math.min(ZOOM_MAX_PERCENT, Math.max(ZOOM_MIN_PERCENT, next * ZOOM_STEP_PERCENT));
}
