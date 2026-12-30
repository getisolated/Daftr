import { Directive, ElementRef, OnDestroy, OnInit, inject, input } from '@angular/core';
import { CompactLayoutService } from '../../core/services/compact-layout.service';
import { swipeCompletes, trackSwipes } from '../../core/utils/swipe.util';

/** Whether something under the finger scrolls sideways that way (code block, table, formatting bar): it keeps its swipe. */
function scrollsSideways(target: Element, dx: number): boolean {
  for (let element: Element | null = target; element; element = element.parentElement) {
    const room = element.scrollWidth - element.clientWidth;

    if (room > 1 && /auto|scroll/.test(getComputedStyle(element).overflowX)) {
      if (dx > 0 ? element.scrollLeft > 0 : element.scrollLeft < room - 1) {
        return true;
      }
    }
  }
  return false;
}

/** Drawer of a phone, on the sidebar: a swipe to the right anywhere on the page opens it, one to the left closes it. */
@Directive({ selector: '[appDrawerSwipe]', standalone: true })
export class DrawerSwipeDirective implements OnInit, OnDestroy {
  private readonly drawer = inject<ElementRef<HTMLElement>>(ElementRef).nativeElement;
  private readonly layout = inject(CompactLayoutService);
  /** The veil behind the drawer, darkened along with the move. */
  readonly appDrawerSwipe = input.required<HTMLElement>();
  private stop: () => void = () => undefined;

  ngOnInit(): void {
    this.stop = trackSwipes(document, {
      accepts: (target, dx) => this.accepts(target, dx),
      moved: dx => this.follow(dx),
      released: (dx, speed) => this.release(dx, speed),
    });
  }

  ngOnDestroy(): void {
    this.stop();
  }

  private accepts(target: Element, dx: number): boolean {
    const open = this.layout.drawerOpen();

    // The graph is moved by hand; the menus and the pages over this one have nothing behind them
    return (open ? dx < 0 : dx > 0) && !this.layout.isCovered() && !target.closest('canvas, input, app-context-menu')
      && !scrollsSideways(target, dx);
  }

  private follow(dx: number): void {
    const width = this.drawer.offsetWidth;
    const shown = Math.max(0, Math.min(width, (this.layout.drawerOpen() ? width : 0) + dx));

    this.drawer.classList.add('drawer-dragged');
    this.drawer.style.left = `${shown - width}px`;
    this.appDrawerSwipe().style.transition = 'none';
    this.appDrawerSwipe().style.opacity = String(shown / width);
  }

  private release(dx: number, speed: number | null): void {
    const open = this.layout.drawerOpen();
    const completes = speed !== null && swipeCompletes(dx, speed, this.drawer.offsetWidth);

    this.layout.setDrawer(completes ? !open : open);
    // Once the class of the new state is there, the styles finish the move from where the finger left it
    requestAnimationFrame(() => {
      this.drawer.classList.remove('drawer-dragged');
      this.drawer.style.left = '';
      this.appDrawerSwipe().style.transition = '';
      this.appDrawerSwipe().style.opacity = '';
    });
  }
}
