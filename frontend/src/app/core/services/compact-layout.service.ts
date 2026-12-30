import { Injectable, inject, signal } from '@angular/core';
import { FindService } from './find.service';
import { PaletteService } from './palette.service';
import { SettingsService } from './settings.service';
import { SyncService } from './sync.service';
import { ViewportService } from './viewport.service';

const DIALOGS = 'app-context-menu, app-confirm-dialog, app-move-to-dialog, app-color-picker, app-profile-menu, app-profile-settings-dialog, app-password-prompt';

/** Asks the sidebar for the actions of a note: it owns its menu and the dialogs that follow. */
export interface NoteMenuRequest {
  noteId: number;
  x: number;
  y: number;
}

/**
 * What is open over the page on a phone: the sidebar as a drawer, the list of the tabs, the outline.
 */
@Injectable({ providedIn: 'root' })
export class CompactLayoutService {
  private readonly viewport = inject(ViewportService);
  private readonly palette = inject(PaletteService);
  private readonly settings = inject(SettingsService);
  private readonly sync = inject(SyncService);
  private readonly find = inject(FindService);

  private readonly _drawerOpen = signal(false);
  private readonly _tabsOpen = signal(false);
  private readonly _outlineOpen = signal(false);
  private readonly _pairingOpen = signal(false);
  private readonly _noteMenu = signal<NoteMenuRequest | null>(null);

  readonly compact = this.viewport.compact;
  readonly drawerOpen = this._drawerOpen.asReadonly();
  readonly tabsOpen = this._tabsOpen.asReadonly();
  readonly outlineOpen = this._outlineOpen.asReadonly();
  /** "Link a device", a page of its own in the synchronization of a phone. */
  readonly pairingOpen = this._pairingOpen.asReadonly();
  readonly noteMenu = this._noteMenu.asReadonly();

  setDrawer(open: boolean): void { this._drawerOpen.set(open); }
  setTabs(open: boolean): void { this._tabsOpen.set(open); }
  setPairing(open: boolean): void { this._pairingOpen.set(open); }
  setOutline(open: boolean): void { this._outlineOpen.set(open); }
  requestNoteMenu(request: NoteMenuRequest | null): void { this._noteMenu.set(request); }

  /** A note was opened: nothing stays over it. */
  closeOverlays(): void {
    this._drawerOpen.set(false);
    this._tabsOpen.set(false);
    this._outlineOpen.set(false);
    this.palette.close();
    this.settings.close();
    this.sync.closeScreen();
  }

  /** Whether something is open over the page and its drawer. */
  isCovered(): boolean {
    return this.palette.isOpen() || this.settings.isOpen() || this.sync.screenOpen() || this._tabsOpen() || this._outlineOpen()
      || this.topDialog() !== undefined || document.querySelector('[data-select-open]') !== null;
  }

  /** The menu or dialog open last; those sliding away do not count. */
  private topDialog(): Element | undefined {
    return [...document.querySelectorAll(DIALOGS)].filter(element => !/-leave/.test(element.className)).at(-1);
  }

  /** Closes what is on top, for the back button of the system: false when only the page is left. */
  closeTopmost(): boolean {
    const select = document.querySelector('[data-select-open] button');
    if (select) {
      select.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      return true;
    }

    // Menus and dialogs belong to their components, which all close on Escape
    const dialog = this.topDialog();
    if (dialog) {
      const listensItself = dialog.matches('app-profile-menu');
      (listensItself ? dialog : document).dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      return true;
    }

    const layers: [boolean, () => void][] = [
      [this.palette.isOpen(), () => this.palette.close()],
      [this.sync.screenOpen() && this._pairingOpen(), () => this._pairingOpen.set(false)],
      [this.sync.screenOpen(), () => this.sync.closeScreen()],
      [this.settings.isOpen(), () => this.settings.back()],
      [this._tabsOpen(), () => this._tabsOpen.set(false)],
      [this._outlineOpen(), () => this._outlineOpen.set(false)],
      [this.find.isOpen(), () => this.find.close()],
      [this._drawerOpen(), () => this._drawerOpen.set(false)],
    ];
    const top = layers.find(([open]) => open);
    top?.[1]();
    return top !== undefined;
  }
}
