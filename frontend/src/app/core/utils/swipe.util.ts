/** Move before a touch is read as a horizontal swipe or left to the page (scroll, text). */
export const SWIPE_SLOP_PX = 10;
/** A finger that stayed longer in place is pressing (menu, text selection), not swiping. */
const PRESS_MS = 350;
/** Speed (px/ms) from which a swipe goes through even when short. */
const FLICK_SPEED = 0.4;

export type SwipeIntent = 'pending' | 'swipe' | 'none';

/** What a touch is, from its move since it started. */
export function swipeIntent(dx: number, dy: number, elapsedMs: number): SwipeIntent {
  if (Math.hypot(dx, dy) < SWIPE_SLOP_PX) {
    return elapsedMs > PRESS_MS ? 'none' : 'pending';
  }
  return elapsedMs <= PRESS_MS && Math.abs(dx) > Math.abs(dy) * 1.5 ? 'swipe' : 'none';
}

/** Whether a released swipe goes through: far enough, or fast enough in its own direction. */
export function swipeCompletes(dx: number, speed: number, size: number): boolean {
  if (Math.abs(speed) >= FLICK_SPEED) {
    return Math.sign(speed) === Math.sign(dx);
  }
  return Math.abs(dx) >= size / 2;
}

export interface SwipeHandlers {
  /** Whether a touch starting there may become a swipe; the direction is known from `dx` once it moves. */
  accepts(target: Element, dx: number): boolean;
  moved(dx: number): void;
  /** `speed` in px/ms; `null` when the touch was interrupted. */
  released(dx: number, speed: number | null): void;
}

/** Follows the horizontal swipes of one finger on `host`; returns how to stop. The vertical scroll stays native. */
export function trackSwipes(host: HTMLElement | Document, handlers: SwipeHandlers): () => void {
  let start: { x: number; y: number; time: number; target: Element } | null = null;
  let swiping = false;
  let last = { x: 0, time: 0 };
  let speed = 0;

  const onStart = (event: TouchEvent): void => {
    if (swiping) {
      finish(null);
    }
    const [touch] = event.touches;
    start = event.touches.length === 1 && touch && event.target instanceof Element
      ? { x: touch.clientX, y: touch.clientY, time: event.timeStamp, target: event.target }
      : null;
  };

  const onMove = (event: TouchEvent): void => {
    const [touch] = event.touches;
    if (!start || !touch) {
      return;
    }

    const dx = touch.clientX - start.x;

    if (!swiping) {
      const intent = swipeIntent(dx, touch.clientY - start.y, event.timeStamp - start.time);
      if (intent === 'pending') {
        return;
      }
      if (intent === 'none' || !event.cancelable || !handlers.accepts(start.target, dx)) {
        start = null;
        return;
      }
      swiping = true;
      last = { x: start.x, time: start.time };
    }

    event.preventDefault();
    const elapsed = event.timeStamp - last.time;
    if (elapsed > 0) {
      speed = (touch.clientX - last.x) / elapsed;
    }
    last = { x: touch.clientX, time: event.timeStamp };
    handlers.moved(dx);
  };

  const finish = (finalSpeed: number | null): void => {
    const dx = start ? last.x - start.x : 0;
    const wasSwiping = swiping;
    start = null;
    swiping = false;
    if (wasSwiping) {
      handlers.released(dx, finalSpeed);
    }
  };

  // A finger that stopped before leaving is no flick
  const onEnd = (event: TouchEvent): void => finish(event.timeStamp - last.time > 80 ? 0 : speed);
  const onCancel = (): void => finish(null);
  const target = host as HTMLElement;

  target.addEventListener('touchstart', onStart, { passive: true });
  target.addEventListener('touchmove', onMove, { passive: false });
  target.addEventListener('touchend', onEnd);
  target.addEventListener('touchcancel', onCancel);

  return () => {
    target.removeEventListener('touchstart', onStart);
    target.removeEventListener('touchmove', onMove);
    target.removeEventListener('touchend', onEnd);
    target.removeEventListener('touchcancel', onCancel);
  };
}
