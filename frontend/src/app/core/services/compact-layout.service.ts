import { Injectable, inject, signal } from '@angular/core';
import { FindService } from './find.service';
import { PaletteService } from './palette.service';
import { SettingsService } from './settings.service';
import { SyncService } from './sync.service';
import { ViewportService } from './viewport.service';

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
  private readonly _noteMenu = signal<NoteMenuRequest | null>(null);

  readonly compact = this.viewport.compact;
  readonly drawerOpen = this._drawerOpen.asReadonly();
  readonly tabsOpen = this._tabsOpen.asReadonly();
  readonly outlineOpen = this._outlineOpen.asReadonly();
  readonly noteMenu = this._noteMenu.asReadonly();

  setDrawer(open: boolean): void { this._drawerOpen.set(open); }
  setTabs(open: boolean): void { this._tabsOpen.set(open); }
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

  /** Closes what is on top, for the back button of the system: false when only the page is left. */
  closeTopmost(): boolean {
    // Menus and dialogs belong to their components, which all close on Escape
    if (document.querySelector('app-context-menu, app-confirm-dialog, app-move-to-dialog, app-color-picker, app-profile-menu, app-profile-settings-dialog, app-password-prompt')) {
      const target = document.querySelector('app-profile-menu, app-profile-settings-dialog, app-password-prompt') ?? document;
      target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      return true;
    }

    const layers: [boolean, () => void][] = [
      [this.palette.isOpen(), () => this.palette.close()],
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
