import {
  Component, OnInit, OnDestroy, ViewChild, computed, effect, inject, untracked, ChangeDetectionStrategy
} from '@angular/core';

import { TabsBarComponent } from './features/tabs/tabs-bar.component';
import { EditorComponent } from './features/editor/editor.component';
import { PaletteComponent } from './features/palette/palette.component';
import { HomeComponent } from './features/home/home.component';
import { SettingsComponent } from './features/settings/settings.component';
import { FormattingBarComponent } from './features/formatting-bar/formatting-bar.component';
import { BacklinksPanelComponent } from './features/backlinks/backlinks-panel.component';
import { SidebarComponent } from './features/sidebar/sidebar.component';
import { ZenSidebarComponent } from './features/sidebar/zen-sidebar.component';
import { MobileTopBarComponent } from './features/mobile/mobile-top-bar.component';
import { MobileTabsComponent } from './features/mobile/mobile-tabs.component';
import { DrawerSwipeDirective } from './features/mobile/drawer-swipe.directive';
import { CompactLayoutService } from './core/services/compact-layout.service';
import { CapabilitiesService } from './core/services/capabilities.service';
import { BackButtonService } from './core/services/back-button.service';
import { PendingSavesService } from './core/services/pending-saves.service';
import { ViewportService } from './core/services/viewport.service';
import { NotesService } from './core/services/notes.service';
import { TabsService } from './core/services/tabs.service';
import { PaletteService } from './core/services/palette.service';
import { ShortcutsService } from './core/services/shortcuts.service';
import { DesktopBridgeService } from './core/services/desktop-bridge.service';
import { LayoutService } from './core/services/layout.service';
import { SettingsService } from './core/services/settings.service';
import { FoldersService } from './core/services/folders.service';
import { SidebarStateService } from './core/services/sidebar-state.service';
import { UpdateService } from './core/services/update.service';
import { FormattingBarService } from './core/services/formatting-bar.service';
import { FileDocsService } from './core/services/file-docs.service';
import { CollectionsService } from './core/services/collections.service';
import { ThemeService } from './core/services/theme.service';
import { ProfilesService } from './core/services/profiles.service';
import { ConfirmDialogAction, ConfirmDialogComponent } from './shared/ui/confirm-dialog.component';
import { ToastStackComponent } from './shared/ui/toast-stack.component';
import { ProfileOfferDialogComponent } from './features/sync/profile-offer-dialog.component';
import { SyncScreenComponent } from './features/sync/sync-screen.component';
import { CollectionSyncService } from './core/services/collection-sync.service';
import { SyncService } from './core/services/sync.service';
import { ToastService } from './core/services/toast.service';
import { QUICK_NOTES_TAB_ID } from './core/models/note.model';
import { I18nService } from './core/i18n/i18n.service';
import { SAMPLE_NOTES, SAMPLE_NOTES_FR, getSampleNotes } from './core/data/sample-notes';
import { findSampleNotesToGather } from './core/utils/sample-notes.util';
import { DEFAULT_SETTINGS } from './core/models/settings.model';
import { nextZoomPercent } from './core/utils/zoom.util';

@Component({
  selector: 'app-root',
  standalone: true,
  imports: [
    TabsBarComponent, EditorComponent, PaletteComponent, HomeComponent, SettingsComponent, SidebarComponent, ZenSidebarComponent, FormattingBarComponent,
    BacklinksPanelComponent, ConfirmDialogComponent, ToastStackComponent, SyncScreenComponent, MobileTopBarComponent, MobileTabsComponent, DrawerSwipeDirective,
    ProfileOfferDialogComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
  },
  template: `
    <div class="app-shell" [class.zen]="zenMode()">
      @if (compact()) {
        <app-mobile-top-bar
          [viewMode]="editor.viewMode()"
          [hasOutline]="editor.headings().length > 0"
          (viewModeChange)="editor.setViewMode($event)"
        />
      } @else {
        <app-tabs-bar />
      }
      <div class="app-body">
        <!-- Zen mode: the sidebar floats over the page, tucked away on the left edge -->
        @if (compact()) {
          <div #veil class="drawer-veil" [class.open]="compactLayout.drawerOpen()" (click)="compactLayout.setDrawer(false)"></div>
          <!-- Always there: it owns the menus and the dialogs of the notes -->
          <app-sidebar [appDrawerSwipe]="veil" [class.drawer-open]="compactLayout.drawerOpen()" />
        } @else if (zenMode()) {
          <app-zen-sidebar />
        } @else if (sidebarVisible()) {
          <app-sidebar />
        }
        <div class="app-main">
          <!-- The page: the formatting bar sits on one of its sides (see data-bar-position), above the backlinks -->
          <div class="app-page" [attr.data-bar-position]="formattingBarPosition()">
            @if (formattingBarShown()) {
              <app-formatting-bar />
            }
            <div class="app-content" [class.wide]="wideMode()">
              <!-- Always keep both in DOM to avoid editor teardown on home navigation -->
              <app-home [style.display]="activeNoteId() !== null ? 'none' : 'flex'" />
              <app-editor
                #editor
                [noteId]="activeNoteId()"
                [style.display]="activeNoteId() === null ? 'none' : 'flex'"
              />
            </div>
          </div>
          @if (backlinksShown()) {
            <app-backlinks-panel />
          }
        </div>
      </div>
      @if (compact()) {
        @if (activeNoteId() === null) {
          <button type="button" class="new-note-fab" animate.leave="fab-leave" [attr.aria-label]="i18n.t('common.newNote')" (click)="createNote()">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>
          </button>
        }
        @if (compactLayout.tabsOpen()) {
          <app-mobile-tabs animate.leave="page-leave" />
        }
      }
      <app-palette />
      <app-settings />
      @if (updateDialog(); as dialog) {
        <app-confirm-dialog
          [title]="dialog.title"
          [message]="dialog.message"
          [actions]="dialog.actions"
          [cancelLabel]="i18n.t('workspace.update.later')"
          (chosen)="onUpdateChoice($event)"
        />
      }
      @if (syncScreenOpen()) {
        <app-sync-screen animate.leave="page-leave" />
      }
      @if (profileOffer(); as offer) {
        <app-profile-offer-dialog [offer]="offer" [currentProfileId]="offerCurrentProfileId()" />
      }
      <app-toast-stack
        [toasts]="toasts.toasts()"
        [closeLabel]="i18n.t('sync.toast.dismiss')"
        (acted)="toasts.act($event)"
        (dismissed)="toasts.dismiss($event)"
      />
    </div>
  `,
  styles: [`
    :host { display: contents; }
    .app-shell {
      display: flex;
      flex-direction: column;
      height: 100vh;
      overflow: hidden;
      background: var(--daftr-bg);
    }
    .app-body {
      position: relative;
      display: flex;
      flex: 1;
      overflow: hidden;
      min-height: 0;
    }
    .app-main {
      display: flex;
      flex-direction: column;
      flex: 1;
      overflow: hidden;
      min-height: 0;
      min-width: 0;
    }
    .app-page {
      display: flex;
      flex-direction: column;
      flex: 1;
      overflow: hidden;
      min-height: 0;
      min-width: 0;
    }
    /* Zen mode: a formatting bar on top would be under the floating title bar */
    .app-shell.zen .app-page[data-bar-position='top']:has(app-formatting-bar) { padding-top: var(--daftr-zen-titlebar-height); }
    .app-page[data-bar-position='bottom'] { flex-direction: column-reverse; }
    .app-page[data-bar-position='left'] { flex-direction: row; }
    .app-page[data-bar-position='right'] { flex-direction: row-reverse; }
    .app-content {
      display: flex;
      flex: 1;
      overflow: hidden;
      min-height: 0;
      min-width: 0;
    }
    .app-content.wide ::ng-deep .cm-editor {
      max-width: none !important;
    }
    .app-content.wide ::ng-deep .home-inner {
      max-width: 100%;
    }
  `],
})
export class AppComponent implements OnInit, OnDestroy {
  @ViewChild('editor') editorRef!: EditorComponent;

  protected readonly i18n = inject(I18nService);
  private notesService = inject(NotesService);
  private tabsService = inject(TabsService);
  private paletteService = inject(PaletteService);
  private shortcutsService = inject(ShortcutsService);
  private bridge = inject(DesktopBridgeService);
  private layoutService = inject(LayoutService);
  private settingsService = inject(SettingsService);
  private foldersService = inject(FoldersService);
  private sidebarState = inject(SidebarStateService);
  private updateService = inject(UpdateService);
  // Injected eagerly: it applies the theme to the document from the first render
  private readonly themeService = inject(ThemeService);
  private formattingBar = inject(FormattingBarService);
  private fileDocs = inject(FileDocsService);
  private collections = inject(CollectionsService);
  private readonly profiles = inject(ProfilesService);
  // Injected eagerly: it follows the sync events from the start (indicator, notifications, received profiles)
  private readonly sync = inject(SyncService);
  // Injected eagerly too: the shared collections (statuses, entries to configure) follow their events from the start
  private readonly collectionSync = inject(CollectionSyncService);
  protected readonly toasts = inject(ToastService);

  protected readonly compactLayout = inject(CompactLayoutService);
  protected readonly compact = this.compactLayout.compact;
  private readonly can = inject(CapabilitiesService).can;
  private readonly backButton = inject(BackButtonService);

  private readonly pendingSaves = inject(PendingSavesService);
  /** In the background the system may stop the app at any time: what was just typed is written right away. */
  private readonly onVisibilityChange = (): void => {
    if (document.visibilityState === 'hidden') {
      void this.pendingSaves.flushAll();
    }
  };

  readonly activeNoteId = this.tabsService.activeNoteId;
  readonly wideMode = this.layoutService.wideMode;
  readonly sidebarVisible = this.sidebarState.visible;
  readonly zenMode = this.layoutService.zenMode;
  /** Only worth its room when there is a note to format (not on the home page). */
  readonly formattingBarShown = computed(() =>
    this.formattingBar.visible() && this.activeNoteId() !== null && !this.formattingBar.previewOnly());
  readonly formattingBarPosition = this.formattingBar.position;
  readonly syncScreenOpen = this.sync.screenOpen;
  readonly profileOffer = this.sync.profileOffer;
  readonly offerCurrentProfileId = this.sync.offerCurrentProfileId;

  /** The read-only quick notes document has no identity of its own to be linked to. */
  readonly backlinksShown = computed(() => {
    const id = this.activeNoteId();
    // Nor do the collection files: they are not part of the notes' links
    return id !== null && id !== QUICK_NOTES_TAB_ID && !this.fileDocs.isFileDoc(id);
  });

  /** Popup offering the update found by the main process; null when closed. */
  readonly updateDialog = computed<{ title: string; message: string; actions: ConfirmDialogAction[] } | null>(() => {
    const info = this.updateService.info();
    if (!info || !this.updateService.dialogOpen()) return null;
    return {
      title: this.i18n.t('workspace.update.title', { version: info.version }),
      message: this.i18n.t(
        info.downloaded ? 'workspace.update.messageDownloaded' : 'workspace.update.messageAvailable',
        { version: info.version, current: info.currentVersion },
      ),
      actions: [{ id: 'install', label: this.i18n.t(info.downloaded ? 'workspace.update.restartNow' : 'workspace.update.updateNow') }],
    };
  });

  private unregisterFns: (() => void)[] = [];
  private unsubscribeNotesChanged: () => void = () => undefined;

  constructor() {
    if (inject(ViewportService).mobile) {
      document.addEventListener('visibilitychange', this.onVisibilityChange);
    }

    // Zen mode keeps the window above the other applications when the setting asks for it (`zenAlwaysOnTop`)
    effect(() => {
      const onTop = this.zenMode() && this.settingsService.settings().zenAlwaysOnTop;
      if (this.can.windowControls) {
        void this.bridge.setAlwaysOnTop(onTop);
      }
    });

    // Opening a note on a phone brings it to the front: the drawer and the pages over it close
    effect(() => {
      this.tabsService.openings();
      if (this.compact()) {
        untracked(() => this.compactLayout.closeOverlays());
      }
    });
    this.backButton.start();

    // The main process zooms the web view; the style sheets need the factor for what is not zoomed (macOS traffic lights)
    effect(() => {
      document.documentElement.style.setProperty('--daftr-zoom', String(this.settingsService.settings().zoomPercent / 100));
    });
  }

  async ngOnInit(): Promise<void> {
    try {
      await this.foldersService.loadAll();
      await this.notesService.loadAll();

      // Seed sample notes on first launch
      if (this.notesService.notes().length === 0) {
        await this.seedSampleNotes();
      }

      await this.gatherLegacySampleNotes();
      this.sidebarState.prune(new Set(this.foldersService.folders().map(f => f.id)));

      const noteIds = new Set(this.notesService.notes().map(n => n.id));
      this.tabsService.restoreSession(noteIds);
      // In the background: the folders of the disk never delay the notes
      this.collections.start();
      void this.profiles.load();
    } catch (err) {
      console.error('[App] Failed to load notes:', err);
    }
    // Notes sent from the quick-note overlay show up without restarting the app
    this.unsubscribeNotesChanged = this.bridge.onNotesChanged(() => { void this.reloadNotesAndFolders(); });
    this.registerShortcuts();
  }

  onUpdateChoice(choice: string | null): void {
    if (choice === 'install') {
      void this.updateService.install();
    } else {
      this.updateService.closeDialog();
    }
  }

  private async reloadNotesAndFolders(): Promise<void> {
    await this.foldersService.loadAll();
    await this.notesService.loadAll();
  }

  /** The sample notes get their own folder so the user can delete them all at once. */
  private async seedSampleNotes(): Promise<void> {
    const language = this.i18n.language();
    const folder = await this.foldersService.create(this.i18n.t('workspace.sample.folderName'), null);

    for (const sample of getSampleNotes(language)) {
      await this.bridge.createNote(sample.title, sample.content, [], folder?.id ?? null);
    }

    if (folder) {
      this.sidebarState.expand(folder.id);
    }

    await this.notesService.loadAll();
  }

  /** One-off for databases seeded before the folders: puts the sample notes into "Getting started". */
  private async gatherLegacySampleNotes(): Promise<void> {
    const treeNotes = this.notesService.notes().map(n => ({
      id: n.id, title: n.title, folderId: n.folderId, sortOrder: n.sortOrder,
    }));
    const toMove = findSampleNotesToGather(this.foldersService.folders(), treeNotes, [...SAMPLE_NOTES, ...SAMPLE_NOTES_FR].map(n => n.title));

    if (toMove.length === 0) {
      return;
    }

    const folder = await this.foldersService.create(this.i18n.t('workspace.sample.folderName'), null);

    if (!folder) {
      return;
    }

    for (const note of toMove) {
      await this.notesService.moveToFolder(note.id, folder.id);
    }
  }

  ngOnDestroy(): void {
    document.removeEventListener('visibilitychange', this.onVisibilityChange);
    this.unregisterFns.forEach(fn => fn());
    this.unsubscribeNotesChanged();
  }

  private registerShortcuts(): void {
    const reg = (def: Parameters<ShortcutsService['register']>[0]) => {
      this.unregisterFns.push(this.shortcutsService.register(def));
    };

    const bind = (id: string, handler: () => void): void => {
      this.unregisterFns.push(this.shortcutsService.bindAction(id, handler));
    };

    // Prevent Ctrl+R from reloading the app
    reg({ key: 'r', ctrl: true, handler: () => { /* noop — block browser reload */ } });

    // Rebindable shortcuts: the key combination comes from the settings (see APP_SHORTCUTS)
    bind('palette.commands', () => this.paletteService.toggle('command'));
    bind('note.new', () => this.createNote());
    bind('tab.close', () => this.tabsService.closeActiveTab());
    bind('tab.next', () => this.tabsService.nextTab());
    bind('tab.prev', () => this.tabsService.prevTab());
    bind('search.global', () => this.paletteService.open('search', this.activeNoteId() !== null ? this.editorRef?.selectedText() ?? '' : ''));
    bind('editor.find', () => { if (this.activeNoteId() !== null) this.editorRef?.openSearch(); });
    bind('editor.replace', () => { if (this.activeNoteId() !== null) this.editorRef?.openSearch(true); });
    bind('editor.preview', () => { if (this.activeNoteId() !== null) this.editorRef?.togglePreview(); });
    bind('editor.previewSide', () => { if (this.activeNoteId() !== null) this.editorRef?.togglePreviewSide(); });
    bind('settings.open', () => this.settingsService.open());
    bind('layout.toggle', () => this.layoutService.toggle());
    bind('layout.zen', () => this.layoutService.toggleZenMode());
    bind('layout.zoomIn', () => this.zoom('in'));
    bind('layout.zoomOut', () => this.zoom('out'));
    bind('layout.zoomReset', () => this.setZoom(DEFAULT_SETTINGS.zoomPercent));
    // Ctrl and the + character, wherever it is: with Shift (AZERTY, QWERTY), alone (QWERTZ) or on the numeric keypad
    reg({ key: '+', ctrl: true, handler: () => this.zoom('in') });
    reg({ key: '+', ctrl: true, shift: true, handler: () => this.zoom('in') });
    // The 0 of the numeric keypad
    reg({ key: '0', ctrl: true, handler: () => this.setZoom(DEFAULT_SETTINGS.zoomPercent) });
    bind('editor.wordWrap', () => {
      void this.settingsService.update({ wordWrap: !this.settingsService.settings().wordWrap });
    });
    bind('theme.select', () => this.paletteService.open('theme'));
    bind('formattingBar.toggle', () => this.formattingBar.toggle());
    bind('sidebar.toggle', () => {
      if (this.zenMode()) this.layoutService.toggleZenSidebar();
      else this.sidebarState.toggleVisible();
    });
    bind('tab.pin', () => this.tabsService.togglePinActiveTab());
    for (let i = 1; i <= 9; i++) {
      bind(`tab.goto.${i}`, () => this.tabsService.setActiveIndex(i - 1));
    }

    reg({
      key: 'Escape', preventDefault: false,
      handler: () => {
        // Escape belongs to an open drop-down first
        if (document.querySelector('[data-select-open]')) return;
        if (this.settingsService.isOpen()) this.settingsService.close();
        else if (this.paletteService.isOpen()) this.paletteService.close();
        else this.editorRef?.closeSearch();
      }
    });

  }

  private zoom(direction: 'in' | 'out'): void {
    this.setZoom(nextZoomPercent(this.settingsService.settings().zoomPercent, direction));
  }

  private setZoom(zoomPercent: number): void {
    if (this.can.windowControls && zoomPercent !== this.settingsService.settings().zoomPercent) {
      void this.settingsService.update({ zoomPercent });
    }
  }

  protected async createNote(): Promise<void> {
    // From the page of a folder, a phone creates the note in it
    const note = await this.notesService.create(this.compact() ? this.sidebarState.selectedFolderId() ?? undefined : undefined);
    this.tabsService.openNewNote(note.id, note.title);
  }
}
