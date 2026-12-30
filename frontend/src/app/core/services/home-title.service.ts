import { Injectable, computed, inject } from '@angular/core';
import { I18nService } from '../i18n/i18n.service';
import { CollectionsService } from './collections.service';
import { FoldersService } from './folders.service';
import { SidebarStateService } from './sidebar-state.service';

/** What the home page lists: the folder (and the tag) selected in the sidebar, or the selected collection. */
@Injectable({ providedIn: 'root' })
export class HomeTitleService {
  private readonly i18n = inject(I18nService);
  private readonly folders = inject(FoldersService);
  private readonly sidebarState = inject(SidebarStateService);
  private readonly collections = inject(CollectionsService);

  readonly title = computed(() => {
    const collection = this.collections.selectedState();

    if (collection) {
      return collection.label;
    }

    const folderId = this.sidebarState.selectedFolderId();
    const tag = this.sidebarState.activeTag();
    const allNotes = this.i18n.t('workspace.home.allNotes');
    const base = folderId === null ? allNotes : (this.folders.getById(folderId)?.name ?? allNotes);

    return tag ? `${base} · #${tag}` : base;
  });
}
