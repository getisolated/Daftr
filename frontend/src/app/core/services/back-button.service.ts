import { Injectable, inject } from '@angular/core';
import { exit, onBackButtonPress } from '@tauri-apps/api/app';
import { CompactLayoutService } from './compact-layout.service';
import { inDesktop } from './desktop-api';
import { TabsService } from './tabs.service';
import { ViewportService } from './viewport.service';

/** Back button (or gesture) of Android: closes what is on top, then goes to the home page, then leaves the app. */
@Injectable({ providedIn: 'root' })
export class BackButtonService {
  private readonly layout = inject(CompactLayoutService);
  private readonly tabs = inject(TabsService);
  private readonly mobile = inject(ViewportService).mobile;

  start(): void {
    if (!this.mobile || !inDesktop()) {
      return;
    }

    onBackButtonPress(() => this.goBack()).catch((error: unknown) => console.error('[Daftr] Back button not handled:', error));
  }

  private goBack(): void {
    if (this.layout.closeTopmost()) {
      return;
    }

    if (this.tabs.activeNoteId() !== null) {
      this.tabs.goHome();
    } else {
      void exit(0);
    }
  }
}
