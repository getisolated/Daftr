import { Injectable, signal } from '@angular/core';
import { COMPACT_MAX_WIDTH_PX, isMobileUserAgent } from '../utils/mobile.util';

/**
 * Whether the app runs on a phone or a tablet, and with one page at a time. The `mobile` and `compact` classes of `<html>`
 * carry it to the styles (`styles/compact.scss`). Never compact on a computer, however narrow its window.
 */
@Injectable({ providedIn: 'root' })
export class ViewportService {
  readonly mobile = typeof navigator !== 'undefined' && isMobileUserAgent(navigator.userAgent);
  private readonly _compact = signal(false);
  readonly compact = this._compact.asReadonly();

  constructor() {
    if (!this.mobile) {
      return;
    }

    const root = document.documentElement;
    const narrow = window.matchMedia(`(max-width: ${COMPACT_MAX_WIDTH_PX}px)`);
    const apply = (): void => {
      this._compact.set(narrow.matches);
      root.classList.toggle('compact', narrow.matches);
    };

    root.classList.add('mobile');
    apply();
    narrow.addEventListener('change', apply);
  }
}
