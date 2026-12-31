import { Directive, ElementRef, OnDestroy, OnInit, inject, output } from '@angular/core';
import { swipeCompletes, trackSwipes } from '../../core/utils/swipe.util';

/** Slides its element away under the finger, to either side; `swipedAway` once it is gone. */
@Directive({ selector: '[appSwipeAway]', standalone: true })
export class SwipeAwayDirective implements OnInit, OnDestroy {
  private readonly element = inject<ElementRef<HTMLElement>>(ElementRef).nativeElement;
  readonly swipedAway = output<void>();
  private stop: () => void = () => undefined;

  ngOnInit(): void {
    this.stop = trackSwipes(this.element, {
      accepts: () => true,
      moved: dx => this.place(dx, false),
      released: (dx, speed) => this.release(dx, speed),
    });
  }

  ngOnDestroy(): void {
    this.stop();
  }

  private place(dx: number, animated: boolean): void {
    const { style, offsetWidth } = this.element;
    style.transition = animated ? 'transform 0.18s ease-out, opacity 0.18s ease-out' : 'none';
    style.transform = dx === 0 ? '' : `translateX(${dx}px)`;
    style.opacity = String(1 - Math.min(1, Math.abs(dx) / (offsetWidth * 1.2)));
  }

  private release(dx: number, speed: number | null): void {
    const width = this.element.offsetWidth;

    if (speed === null || !swipeCompletes(dx, speed, width)) {
      this.place(0, true);
      return;
    }

    this.place(Math.sign(dx) * width * 1.2, true);
    setTimeout(() => this.swipedAway.emit(), 180);
  }
}
