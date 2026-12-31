import {
  Component, OnDestroy, OnChanges, Input, SimpleChanges,
  ElementRef, ViewChild, inject, ChangeDetectionStrategy, signal, computed, effect, untracked, afterRenderEffect, viewChild
} from '@angular/core';


// CodeMirror
import { Command, EditorView, keymap, lineNumbers, drawSelection, dropCursor, highlightActiveLine, rectangularSelection } from '@codemirror/view';
import { Compartment, EditorState, Extension, Prec } from '@codemirror/state';
import {
  defaultKeymap, history, historyKeymap, indentWithTab,
} from '@codemirror/commands';
import { searchKeymap, search, selectNextOccurrence, selectSelectionMatches } from '@codemirror/search';
import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { languages } from '@codemirror/language-data';
import { bracketMatching, syntaxTree } from '@codemirror/language';

import { editorHighlight } from '../../shared/codemirror/editor-highlight';
import { linkStatusFacet, markdownDecorationPlugin, markdownDecorationTheme } from '../../shared/codemirror/markdown-decorations';
import { noteTimestamps, noteTimestampsTheme, setTimestampBlocks, timestampBlocks } from '../../shared/codemirror/note-timestamps';
import { QuickNoteHandlers, editingQuickNote, quickNotesEditing } from '../../shared/codemirror/quick-notes-editing';
import { draftBlocks, toggleDraft } from '../../shared/codemirror/draft-blocks';
import { ContextMenuComponent, ContextMenuEntry } from '../../shared/context-menu/context-menu.component';
import { OutlineHeading, extractHeadings, findHeadingByAnchor } from '../../shared/codemirror/outline';
import { findActiveHeading, revealScrollTop } from '../../core/utils/outline-tracking.util';
import { linkAnchor } from '../../core/utils/heading-anchor.util';
import { cursorResync } from '../../shared/codemirror/cursor-resync';
import { keepCaretInView } from '../../shared/codemirror/keep-caret-in-view';
import { hiddenSearchPanel } from '../../shared/codemirror/hidden-search-panel';
import { linkNavigation } from '../../shared/codemirror/link-navigation';
import { noteLinkCompletion } from '../../shared/codemirror/note-link-completion';
import { DesktopBridgeService } from '../../core/services/desktop-bridge.service';
import { LinkStatus, createLinkResolver, createNoteUrlResolver, linkStatus, parseNoteUrl } from '../../core/utils/note-paths.util';
import { EditorViewMode, NoteViewState, PreviewScrollRequest, RemoteDeletion } from '../../core/models/editor.model';
import { MarkdownPreviewComponent } from '../preview/markdown-preview.component';
import { TranslationKey } from '../../core/i18n/translations';
import { NoteExportService } from '../../core/services/note-export.service';
import { PendingSavesService } from '../../core/services/pending-saves.service';
import { noteExportMenu } from '../../core/utils/export-menu.util';
import { TABLE_ACTION_PREFIX, tableMenu } from '../../core/utils/table-menu.util';
import { FoldersService } from '../../core/services/folders.service';
import { AppSettings, QUICK_NOTE_TAG } from '../../core/models/settings.model';
import { slashCommandExtensions, slashPlaceholder } from '../../shared/codemirror/slash-commands';
import { indentListItems, orderedListRenumbering, outdentListItems } from '../../shared/codemirror/list-indent';
import { insertLink, wrapRanges } from '../../shared/codemirror/formatting-commands';
import { hiddenScrollbar } from '../../shared/codemirror/hidden-scrollbar';
import {
  DEFAULT_OCCURRENCE_OPTIONS, OccurrenceOptions, occurrenceSelection, selectAllMatches, selectNextMatch,
} from '../../shared/codemirror/occurrence-selection';
import { TableAction, applyTableAction, describeTableAtCursor, formatTableAtCursor, tableExtensions } from '../../shared/codemirror/table-extension';
import { tableInsertButtons } from '../../shared/codemirror/table-insert-buttons';
import { NotesService } from '../../core/services/notes.service';
import { LinkRenameService } from '../../core/services/link-rename.service';
import { SettingsService } from '../../core/services/settings.service';
import { FormattingBarService } from '../../core/services/formatting-bar.service';
import { ThemeService } from '../../core/services/theme.service';
import { TabsService } from '../../core/services/tabs.service';
import { LayoutService } from '../../core/services/layout.service';
import { CompactLayoutService } from '../../core/services/compact-layout.service';
import { ViewportService } from '../../core/services/viewport.service';
import { acceleratorToCodeMirrorKey } from '../../core/utils/accelerator.util';
import { Note, QUICK_NOTES_TAB_ID, QUICK_NOTES_TITLE } from '../../core/models/note.model';
import { CollectionFileRef } from '../../core/models/collection.model';
import { CollectionsService } from '../../core/services/collections.service';
import { FileDocsService } from '../../core/services/file-docs.service';
import {
  CollectionIndex, CollectionTarget, baseName, collectionLinkStatus, folderPage, indexCollection, resolveRelativeLink, resolveRelativePath,
} from '../../core/utils/collection.util';
import { ImageRevisions, imageRevision as imageRevisionOf, versionedImageUrl } from '../../core/utils/collection-images.util';
import { convertFileSrc } from '@tauri-apps/api/core';
import { inDesktop } from '../../core/services/desktop-api';
import { ImageResolver } from '../../shared/markdown/markdown-renderer';
import { fileBreadcrumbs, noteBreadcrumbs } from '../../core/utils/breadcrumbs.util';
import { noteDisplayTitle } from '../../core/utils/note-title.util';
import { viewModeOnOpen } from '../../core/utils/tab-view-mode.util';

/** Protocol of the main process serving the images of the collections (crate `desktop`, file_protocol.rs). */
const COLLECTION_FILE_SCHEME = 'collection-file';
import { FindService, selectedSearchText } from '../../core/services/find.service';
import { FindPanelComponent } from '../find/find-panel.component';
import { PreviewFind } from '../../core/models/find.model';
import { I18nService } from '../../core/i18n/i18n.service';
import { translatorFacet } from '../../shared/codemirror/translator';
import { reloadTransaction, remoteTransaction } from '../../shared/codemirror/remote-changes';
import { SyncService } from '../../core/services/sync.service';
import { NotesSynced } from '../../core/models/sync.model';
import { remoteChangeLabel, remoteDeletionLabel } from '../../core/utils/sync.util';
import { CollectionConflictBannerComponent } from '../sync/collection-conflict-banner.component';

/** The multi-cursor commands of the search keymap are rebindable shortcuts (see buildShortcutsKeymap): their defaults would stay bound. */
const MULTI_CURSOR_COMMANDS = new Set<Command>([selectNextOccurrence, selectSelectionMatches]);

/** How long the anchor of a followed link waits for the file it opens (a collection file is read from the disk). */
const CARRIED_ANCHOR_MS = 3000;

/** Delay before the preview follows the text being typed. */
const PREVIEW_REFRESH_MS = 150;

/** Delay before an edit is saved. */
const SAVE_DEBOUNCE_MS = 1000;

/** How long "Changed on <device>" stays after the open note received changes from another device. */
const REMOTE_CHANGE_BADGE_MS = 8000;

/** Same drawings as in the formatting bar and on the hovered quick note. */
const ICON_DRAFT = 'M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z';
const ICON_CONVERT = 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M12 18v-6M9 15h6';

@Component({
  selector: 'app-editor',
  standalone: true,
  imports: [CollectionConflictBannerComponent, ContextMenuComponent, FindPanelComponent, MarkdownPreviewComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    '[class.zen]': 'layout.zenMode()',
  },
  template: `
    <app-collection-conflict-banner [file]="activeFile()" />
    @if (fileBanner(); as banner) {
      <div class="file-banner" role="alert" [class.error]="banner.kind !== 'conflict'">
        @if (banner.kind === 'conflict') {
          <span>{{ i18n.t('editor.fileBanner.conflict') }}</span>
          <button type="button" (click)="reloadFromDisk()">{{ i18n.t('editor.fileBanner.reload') }}</button>
          <button type="button" (click)="fileBanner.set(null)">{{ i18n.t('editor.fileBanner.keepMine') }}</button>
        } @else {
          <span>{{ i18n.t(banner.kind === 'unreadable' ? 'editor.fileBanner.unreadable' : 'editor.fileBanner.unsaved', { path: banner.path, error: banner.error }) }}</span>
          <button type="button" (click)="fileBanner.set(null)">{{ i18n.t('editor.fileBanner.dismiss') }}</button>
        }
      </div>
    }
    @if (remoteDeletion(); as deletion) {
      <div class="file-banner error" role="alert">
        <span>{{ deletionLabel(deletion) }}</span>
        <button type="button" (click)="restoreNote()">{{ i18n.t('sync.editor.restore') }}</button>
      </div>
      @if (restoreError(); as message) {
        <div class="file-banner error" role="alert"><span>{{ message }}</span></div>
      }
    }
    @if (breadcrumbs().length > 0) {
      <nav class="breadcrumbs" [attr.aria-label]="i18n.t('editor.breadcrumbs.label')">
        @for (segment of breadcrumbs(); track $index; let last = $last) {
          <span class="crumb" [class.current]="last" [title]="segment">{{ segment }}</span>
          @if (!last) {
            <svg class="crumb-separator" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <polyline points="9 6 15 12 9 18" />
            </svg>
          }
        }
      </nav>
    }
    <div class="editor-wrapper" [attr.data-view-mode]="viewMode()">
      @if (activeNote()) {
        @if (remoteChange(); as change) {
          <div class="remote-change" role="status">{{ change }}</div>
        }
        <div class="view-modes" role="group" [attr.aria-label]="i18n.t('editor.viewMode.label')">
          @for (mode of viewModes; track mode.id) {
            <button
              type="button"
              class="view-mode"
              [class.active]="viewMode() === mode.id"
              [attr.aria-pressed]="viewMode() === mode.id"
              [title]="i18n.t(mode.labelKey) + (mode.shortcut ? ' (' + shortcutLabel(mode.shortcut) + ')' : '')"
              (mousedown)="$event.preventDefault()"
              (click)="setViewMode(mode.id)"
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                @switch (mode.id) {
                  @case ('source') { <path d="m16 18 6-6-6-6M8 6l-6 6 6 6" /> }
                  @case ('split') { <rect x="3" y="3" width="18" height="18" rx="2" /><path d="M12 3v18" /> }
                  @case ('preview') { <path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" /> }
                }
              </svg>
            </button>
          }
        </div>
        <div class="editor-host" #editorHost></div>
        @if (viewMode() !== 'source') {
          <!-- Loaded on first use: markdown-it and DOMPurify stay out of the startup bundle -->
          @defer (on immediate) {
            <app-markdown-preview
              class="preview"
              [content]="previewContent()"
              [linkStatus]="linkStatusOf()"
              [resolveImage]="imageResolver()"
              [imageRevisions]="imageRevisions()"
              [scrollRequest]="previewScroll()"
              [find]="previewFind()"
              [headingLines]="previewHeadingLines()"
              (linkClicked)="followLink($event)"
              (scrolledToLine)="syncEditorToLine($event)"
              (activeHeadingChange)="followPreviewHeading($event)"
            />
          }
        }
        <!-- Right column: the find panel takes the place of the outline while it is open -->
        @if (find.isOpen()) {
          <app-find-panel />
        } @else if (outlineShown()) {
          @if (compactLayout.compact()) {
            <div class="toc-backdrop" animate.leave="veil-leave" (click)="compactLayout.setOutline(false)"></div>
          }
          <nav #toc class="toc" animate.leave="sheet-leave" [attr.aria-label]="i18n.t('editor.toc.label')">
            @if (compactLayout.compact()) {
              <div class="toc-title">{{ i18n.t('editor.toc.label') }}</div>
            }
            @for (heading of headings(); track heading.from; let i = $index) {
              <button
                type="button"
                class="toc-item"
                [class.toc-h2]="heading.level === 2"
                [class.toc-h3]="heading.level === 3"
                [class.active]="i === activeHeading()"
                [title]="heading.text"
                (click)="goToHeading(heading); compactLayout.setOutline(false)"
              >{{ heading.text }}</button>
            }
          </nav>
        }
      } @else {
        <div class="editor-empty">
          <div class="empty-content">
            <div class="empty-icon">
              <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1">
                <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
                <polyline points="14 2 14 8 20 8"/>
                <line x1="16" y1="13" x2="8" y2="13"/>
                <line x1="16" y1="17" x2="8" y2="17"/>
                <polyline points="10 9 9 9 8 9"/>
              </svg>
            </div>
            <p class="empty-title">{{ i18n.t('editor.empty.title') }}</p>
            <p class="empty-hint">
              {{ i18n.t('editor.empty.press') }} <kbd>{{ shortcutLabel('note.new') }}</kbd> {{ i18n.t('editor.empty.toCreate') }}<br>
              {{ i18n.t('editor.empty.or') }} <kbd>{{ shortcutLabel('palette.commands') }}</kbd> {{ i18n.t('editor.empty.toSearch') }}
            </p>
          </div>
        </div>
      }
    </div>
    @if (ctxMenu(); as menu) {
      <app-context-menu
        animate.leave="sheet-leave"
        [items]="menu.items"
        [x]="menu.x"
        [y]="menu.y"
        (action)="onCtxAction($event)"
        (closed)="ctxMenu.set(null)"
      />
    }
  `,
  styleUrls: ['./editor.component.scss'],
})
export class EditorComponent implements OnDestroy, OnChanges {
  @Input() noteId: number | null = null;
  @ViewChild('editorHost') editorHost!: ElementRef<HTMLElement>;
  @ViewChild(MarkdownPreviewComponent) preview?: MarkdownPreviewComponent;
  private readonly toc = viewChild<ElementRef<HTMLElement>>('toc');

  private notes = inject(NotesService);
  private linkRename = inject(LinkRenameService);
  private folders = inject(FoldersService);
  private bridge = inject(DesktopBridgeService);
  private tabs = inject(TabsService);
  protected settingsService = inject(SettingsService);
  protected readonly i18n = inject(I18nService);
  private themeService = inject(ThemeService);
  private formattingBar = inject(FormattingBarService);
  private noteExport = inject(NoteExportService);
  protected readonly find = inject(FindService);
  private fileDocs = inject(FileDocsService);
  private collections = inject(CollectionsService);
  protected readonly layout = inject(LayoutService);
  protected readonly compactLayout = inject(CompactLayoutService);
  private readonly touch = inject(ViewportService).mobile;

  readonly activeNote = signal<Note | null>(null);
  /** The collection file open, `null` for a note (the conflict banner looks at it). */
  protected readonly activeFile = computed(() => this.fileDocs.refFor(this.activeNote()?.id ?? null));
  readonly headings = signal<OutlineHeading[]>([]);
  readonly activeHeading = signal(-1);
  /** Problem with the collection file being edited: changed on disk meanwhile, or unreadable. */
  protected readonly fileBanner = signal<{ kind: 'conflict' | 'unreadable' | 'unsaved'; path: string; error: string } | null>(null);
  /** Last text written to (or read from) the disk for the open file: its own change events are not reloads. */
  private fileContentOnDisk: string | null = null;
  private readonly sync = inject(SyncService);
  /** "Changed on <device>": the open note just received changes from another device. */
  protected readonly remoteChange = signal<string | null>(null);
  private remoteChangeTimer: ReturnType<typeof setTimeout> | null = null;
  /** The open note was deleted on another device: read-only, with "Restore". */
  protected readonly remoteDeletion = signal<RemoteDeletion | null>(null);
  protected readonly restoreError = signal<string | null>(null);
  /** Notes of the open tabs deleted on another device, shown again (read-only) when their tab comes back. */
  private readonly remoteDeletions = new Map<number, RemoteDeletion>();
  private readonly unsubscribeNotesSynced = this.sync.onNotesSynced(event => { void this.onNotesSynced(event); });
  /** Saves started so far: a read overtaken by a save is left to the save's answer, which is newer. */
  private saveCount = 0;
  private savesInFlight = 0;
  /** The writes, one at a time and in order: each save is built on the previous one. */
  private writeQueue: Promise<unknown> = Promise.resolve();
  /** The open note changed while a save was in flight: read again once the saves are answered. */
  private refreshPending = false;
  /** A profile switch reloads the window: the edit still waiting for its debounce is written first. */
  private readonly unregisterPendingSave = inject(PendingSavesService).register(() => this.flushPendingSave());

  /** The quick notes are a list of short notes: an outline of their headings would mean nothing. Never in zen mode. */
  protected readonly outlineShown = computed(() =>
    (this.compactLayout.compact() ? this.compactLayout.outlineOpen() : this.settingsService.settings().showOutline) && !this.layout.zenMode() && this.headings().length > 0 && this.activeNote()?.id !== QUICK_NOTES_TAB_ID
  );

  /**
   * Source lines of the headings whose chapter the preview follows: shown alone only. Side by side, the editor leads the
   * outline (exact heading positions, and the preview follows its scroll anyway): a single source, no back and forth.
   */
  protected readonly previewHeadingLines = computed(() =>
    this.viewMode() === 'preview' ? this.headings().map(heading => heading.line) : []
  );

  /** Source, preview, or both side by side. Remembered by each tab; a newly opened note takes the mode of the last note shown. */
  readonly viewMode = signal<EditorViewMode>('source');
  /** A note was shown since the app started: `viewMode` is its mode, not the default one. */
  private noteShown = false;
  private carriedAnchor: { anchor: string; at: number } | null = null;
  /** Text shown by the preview; follows the editor with a short delay while the preview is shown. */
  protected readonly previewContent = signal('');
  /** Line the preview must bring to the top (editor scrolled, side by side). */
  protected readonly previewScroll = signal<PreviewScrollRequest | null>(null);
  private previewDebounce: ReturnType<typeof setTimeout> | null = null;
  /** Next slice of the parse of a long note, for its outline (see `refreshOutline`). */
  private outlineParse: ReturnType<typeof setTimeout> | null = null;
  /** The search, highlighted in the preview too; a new request each time the user moves to a match. */
  protected readonly previewFind = computed<PreviewFind | null>(() => {
    if (!this.find.isOpen()) {
      return null;
    }

    this.find.revealRequest();
    return {
      options: this.find.options(),
      lines: this.find.matches().map(match => match.line),
      current: this.find.currentIndex(),
      reveal: this.viewMode() === 'preview',
    };
  });
  /** Set while the editor scrolls because of the preview: that scroll must not be echoed back. */
  private syncingFromPreview = false;
  /** Scroll and cursor of each open tab when it was left. */
  private readonly viewStates = new Map<number, NoteViewState>();

  protected readonly viewModes: { id: EditorViewMode; labelKey: TranslationKey; shortcut: string | null }[] = [
    { id: 'source', labelKey: 'editor.viewMode.source', shortcut: null },
    { id: 'split', labelKey: 'editor.viewMode.split', shortcut: 'editor.previewSide' },
    { id: 'preview', labelKey: 'editor.viewMode.preview', shortcut: 'editor.preview' },
  ];

  /** Where the open note sits: the notes or its collection, the folders, then the note (setting `showBreadcrumbs`). */
  protected readonly breadcrumbs = computed<string[]>(() => {
    const note = this.activeNote();
    if (!this.settingsService.settings().showBreadcrumbs || !note || note.id === QUICK_NOTES_TAB_ID) {
      return [];
    }

    const file = this.fileDocs.refFor(note.id);
    if (file) {
      const state = this.collections.states().find(candidate => candidate.collection.path === file.root);
      return fileBreadcrumbs(state?.label ?? baseName(file.root), file.path);
    }
    return noteBreadcrumbs(this.i18n.t('common.notes'), note.folderId, this.folders.folders(), noteDisplayTitle(note.title, this.i18n.t));
  });

  /** In a collection file, relative images are read from the disk, next to the file (see the `collection-file` protocol). */
  protected readonly imageResolver = computed<ImageResolver | null>(() => {
    const file = this.fileDocs.refFor(this.activeNote()?.id ?? null);
    if (!file || !inDesktop()) {
      return null;
    }
    return src => {
      const path = resolveRelativePath(file.path, src);

      if (!path) {
        return null;
      }
      // Untracked: a changed image is patched in the preview (see `imageRevisions`), without rendering the page again
      const revisions = untracked(() => this.collections.imageRevisions().get(file.root));
      return versionedImageUrl(convertFileSrc(`${file.root}\n${path}`, COLLECTION_FILE_SCHEME), imageRevisionOf(revisions, path));
    };
  });

  /** Images of the collection of the open file changed on disk: the preview loads them again. */
  protected readonly imageRevisions = computed<ImageRevisions | null>(() => {
    const file = this.fileDocs.refFor(this.activeNote()?.id ?? null);
    return (file && this.collections.imageRevisions().get(file.root)) || null;
  });

  /** Whether a link target exists, shared by the editor decorations and the preview. */
  protected readonly linkStatusOf = computed<(target: string) => LinkStatus>(() => {
    // In a collection file, links lead to the other files of the collection (as `followLink` does)
    const file = this.fileDocs.refFor(this.activeNote()?.id ?? null);
    if (file) {
      const index = this.collectionIndex(file.root);
      return target => collectionLinkStatus(file.path, target, index);
    }

    const notes = this.notes.notes();
    const resolve = createLinkResolver(notes.filter(n => !n.tags.includes(QUICK_NOTE_TAG)), this.folders.folders());
    const findNote = createNoteUrlResolver(notes);
    return target => linkStatus(target, resolve, url => findNote(url) !== null);
  });
  readonly ctxMenu = signal<{ items: ContextMenuEntry[]; x: number; y: number } | null>(null);

  private editorView: EditorView | null = null;
  private readonly shortcutsCompartment = new Compartment();
  private readonly themeCompartment = new Compartment();
  private readonly lineNumbersCompartment = new Compartment();
  private readonly wrapCompartment = new Compartment();
  private readonly scrollbarCompartment = new Compartment();
  private readonly trailingLineCompartment = new Compartment();
  private readonly linkStatusCompartment = new Compartment();
  private readonly remoteReadOnlyCompartment = new Compartment();
  private saveDebounce: ReturnType<typeof setTimeout> | null = null;
  private isUpdatingFromModel = false;
  /** Ctrl+D / Ctrl+Shift+L options, kept from one note to the next. */
  private occurrenceOptions: OccurrenceOptions = DEFAULT_OCCURRENCE_OPTIONS;
  private loadGeneration = 0;

  protected shortcutLabel(id: string): string {
    return this.settingsService.shortcutLabel(id);
  }

  constructor() {
    // A long outline scrolls along with the reading
    afterRenderEffect(() => {
      const index = this.activeHeading();
      const toc = this.toc()?.nativeElement;
      if (toc) this.revealActiveHeading(toc, index);
    });

    // No room side by side on a phone
    effect(() => {
      if (this.compactLayout.compact() && this.viewMode() === 'split') untracked(() => this.viewMode.set('source'));
    });

    // Full preview: the formatting bar has nothing to act on
    effect(() => this.formattingBar.setPreviewOnly(this.viewMode() === 'preview'));
    this.formattingBar.onFollowLink(target => this.followLink(target));
    // The quick notes document follows new notes sent from the overlay while it is open
    effect(() => {
      const document = this.notes.quickNotesDocument();
      untracked(() => this.refreshQuickNotesView(document));
    });

    effect(() => {
      this.themeService.kind();
      untracked(() => {
        this.editorView?.dispatch({ effects: this.themeCompartment.reconfigure(this.buildThemeMode()) });
      });
    });

    effect(() => {
      const settings = this.settingsService.settings();
      untracked(() => {
        this.editorView?.dispatch({
          effects: [
            this.trailingLineCompartment.reconfigure(this.buildTrailingLine(settings)),
            this.lineNumbersCompartment.reconfigure(this.buildLineNumbers(settings)),
            this.wrapCompartment.reconfigure(this.buildWrapping(settings)),
            this.scrollbarCompartment.reconfigure(this.buildScrollbar(settings)),
          ],
        });
      });
    });

    // The open note was changed outside the editor (an AI through the MCP server, then `notes:changed` reloaded the list)
    effect(() => {
      const notes = this.notes.notes();
      untracked(() => this.onExternalNoteChange(notes));
    });

    // A collection file open here was changed by another program
    effect(() => {
      const change = this.collections.lastChange();
      untracked(() => { void this.onDiskChange(change); });
    });

    // Links turn red / back to normal as notes are created, renamed or deleted
    effect(() => {
      const status = this.linkStatusOf();
      untracked(() => {
        this.editorView?.dispatch({ effects: this.linkStatusCompartment.reconfigure(linkStatusFacet.of(status)) });
      });
    });

    effect(() => {
      this.settingsService.appShortcuts();
      untracked(() => {
        this.editorView?.dispatch({ effects: this.shortcutsCompartment.reconfigure(this.buildShortcutsKeymap()) });
      });
    });
  }

  /** Applies a view mode; the preview gets the current text at once. */
  setViewMode(mode: EditorViewMode): void {
    if (mode !== 'source' && this.editorView) {
      this.previewContent.set(this.editorView.state.doc.toString());
    }
    this.viewMode.set(mode);

    const noteId = this.activeNote()?.id;
    if (noteId !== undefined) {
      this.tabs.setViewMode(noteId, mode);
    }

    if (mode !== 'preview') {
      setTimeout(() => {
        if (!this.editorView) return;
        // Shown again, the editor leads the outline
        this.refreshActiveHeading(this.editorView);
        this.editorView.focus();
      }, 0);
    }
  }

  /** Ctrl+K P: preview ↔ source. */
  togglePreview(): void {
    this.setViewMode(this.viewMode() === 'preview' ? 'source' : 'preview');
  }

  /** Ctrl+K V: preview beside the editor ↔ source. */
  togglePreviewSide(): void {
    this.setViewMode(this.viewMode() === 'split' ? 'source' : 'split');
  }

  /** The preview was scrolled: the editor follows (side by side only). */
  protected syncEditorToLine(line: number): void {
    const view = this.editorView;

    if (!view || this.viewMode() !== 'split') {
      return;
    }

    const doc = view.state.doc;
    const whole = Math.min(doc.lines, Math.max(1, Math.floor(line)));
    const block = view.lineBlockAt(doc.line(whole).from);
    const nextTop = whole < doc.lines ? view.lineBlockAt(doc.line(whole + 1).from).top : block.bottom;

    this.syncingFromPreview = true;
    view.scrollDOM.scrollTop = block.top + (line - whole) * (nextTop - block.top);
  }

  /** The editor was scrolled: the preview follows (side by side only). */
  private syncPreviewToEditor(view: EditorView): void {
    if (this.syncingFromPreview) {
      this.syncingFromPreview = false;
      return;
    }

    if (this.viewMode() !== 'split') {
      return;
    }

    const block = view.lineBlockAtHeight(view.scrollDOM.scrollTop);
    const line = view.state.doc.lineAt(block.from).number;
    const ratio = block.height > 0 ? (view.scrollDOM.scrollTop - block.top) / block.height : 0;
    this.previewScroll.set({ line: line + Math.max(0, Math.min(1, ratio)) });
  }

  /** While the preview is shown, it follows the text with a short delay (rendering the whole note on every key is wasted). */
  private schedulePreviewRefresh(view: EditorView): void {
    if (this.viewMode() === 'source') {
      return;
    }

    if (this.previewDebounce) clearTimeout(this.previewDebounce);
    this.previewDebounce = setTimeout(() => this.previewContent.set(view.state.doc.toString()), PREVIEW_REFRESH_MS);
  }

  ngOnChanges(changes: SimpleChanges): void {
    if (changes['noteId']) {
      this.loadNote(this.noteId);
    }
  }

  ngOnDestroy(): void {
    this.unregisterPendingSave();
    this.unsubscribeNotesSynced();
    if (this.remoteChangeTimer) clearTimeout(this.remoteChangeTimer);
    this.editorView?.destroy();
    if (this.saveDebounce) clearTimeout(this.saveDebounce);
    if (this.previewDebounce) clearTimeout(this.previewDebounce);
  }

  private async loadNote(id: number | null): Promise<void> {
    const generation = ++this.loadGeneration;
    const previousId = this.activeNote()?.id ?? null;
    // Read before any wait: the mode of the last note shown, inherited by a newly opened one. Kept through the home
    // page, which a collection opens when expanded on the way to one of its files
    const leftMode = this.noteShown ? this.viewMode() : null;
    this.saveViewState();

    // Always flush pending save before switching notes
    await this.flushPendingSave();

    // Abort if a newer load was started while flushing
    if (generation !== this.loadGeneration) return;

    // A note whose tab was just closed while still empty (e.g. Ctrl+N then Ctrl+W) is not worth keeping
    if (previousId !== null && previousId !== id && previousId !== QUICK_NOTES_TAB_ID && !this.tabs.isOpen(previousId)) {
      await this.notes.deleteIfEmpty(previousId);
    }

    if (id === null) {
      this.activeNote.set(null);
      this.destroyEditor();
      return;
    }

    try {
      const file = this.fileDocs.refFor(id);
      const deletion = this.remoteDeletions.get(id) ?? null;
      this.fileBanner.set(null);
      this.hideRemoteChange();
      this.remoteDeletion.set(deletion);
      this.restoreError.set(null);
      let note: Note | null;

      if (id === QUICK_NOTES_TAB_ID) {
        note = this.buildQuickNotesDocument();
      } else if (deletion) {
        note = deletion.note;
      } else if (file) {
        note = await this.buildFileDocument(id, file);
      } else {
        note = await this.notes.getById(id);
      }
      // Abort if a newer load was started while fetching
      if (generation !== this.loadGeneration) return;
      this.activeNote.set(note);
      this.previewContent.set(note?.content ?? '');
      const anchor = this.takeCarriedAnchor();
      const tabMode = this.tabs.tabs().find(tab => tab.noteId === id)?.viewMode;
      const mode = viewModeOnOpen(tabMode, leftMode, this.settingsService.settings().openInPreview);
      this.viewMode.set(mode);
      this.noteShown = true;
      this.tabs.setViewMode(id, mode);
      // Wait for DOM to update
      setTimeout(() => {
        if (generation !== this.loadGeneration) return;
        this.initEditor(note?.content ?? '', id === QUICK_NOTES_TAB_ID);
        // A link to a chapter of another page (`guide.md#install`); otherwise back where the tab was left
        if (anchor) this.goToAnchor(anchor, 'auto');
        else this.restoreViewState(id, generation);
      }, 0);
    } catch (err) {
      console.error('[Editor] Failed to load note:', err);
    }
  }

  /** Remembers where the shown tab is (scroll, cursor), and forgets the tabs closed since. */
  private saveViewState(): void {
    const view = this.editorView;
    const id = this.activeNote()?.id;

    for (const noteId of this.viewStates.keys()) {
      if (!this.tabs.isOpen(noteId)) this.viewStates.delete(noteId);
    }

    // A note deleted on another device whose tab was closed is gone for good here
    for (const noteId of this.remoteDeletions.keys()) {
      if (!this.tabs.isOpen(noteId)) this.remoteDeletions.delete(noteId);
    }

    if (!view || id === undefined) {
      return;
    }

    const { anchor, head } = view.state.selection.main;
    const mode = this.viewMode();
    let editorTop: NoteViewState['editorTop'] = null;

    // Hidden (preview only), the editor has no scroll to read
    if (mode !== 'preview') {
      const scrollTop = view.scrollDOM.scrollTop;
      const block = view.lineBlockAtHeight(scrollTop - view.documentPadding.top);
      editorTop = { pos: block.from, offset: scrollTop - view.documentPadding.top - block.top };
    }

    const previewTop = mode === 'preview' ? this.preview?.scrollTop() ?? null : null;
    this.viewStates.set(id, { anchor, head, editorTop, previewTop });
  }

  private restoreViewState(id: number, generation: number): void {
    const view = this.editorView;
    const saved = this.viewStates.get(id);

    if (this.viewMode() === 'preview') {
      // The preview stays the same element from one note to the next: a note never shown starts at the top
      const top = saved?.previewTop ?? 0;
      requestAnimationFrame(() => {
        if (generation === this.loadGeneration) this.preview?.restoreScroll(top);
      });
    }

    if (!view || !saved) {
      return;
    }

    // The note may have changed meanwhile (another program, the AI): the positions stay inside it
    const length = view.state.doc.length;
    const clamp = (pos: number): number => Math.min(pos, length);
    view.dispatch({
      selection: { anchor: clamp(saved.anchor), head: clamp(saved.head) },
      effects: saved.editorTop && this.viewMode() !== 'preview'
        ? EditorView.scrollIntoView(clamp(saved.editorTop.pos), { y: 'start', yMargin: -saved.editorTop.offset })
        : [],
    });
  }

  private async flushPendingSave(): Promise<void> {
    if (this.saveDebounce) {
      clearTimeout(this.saveDebounce);
      this.saveDebounce = null;
      const cur = this.activeNote();
      if (cur && this.editorView) {
        await this.saveNote(cur.id, this.editorView.state.doc.toString());
      }
    }
  }

  private destroyEditor(): void {
    this.cancelOutlineParse();
    this.editorView?.destroy();
    this.editorView = null;
    this.headings.set([]);
    this.activeHeading.set(-1);
    this.formattingBar.attach(null);
    this.find.attach(null);
  }

  private initEditor(content: string, readOnly = false): void {
    this.destroyEditor();
    if (!this.editorHost?.nativeElement) return;

    const updateListener = EditorView.updateListener.of(update => {
      if (update.docChanged || update.selectionSet) {
        this.formattingBar.refresh(update.state);
      }
      this.find.refresh(update);
      if (update.docChanged) {
        this.refreshOutline(update.view);
        this.schedulePreviewRefresh(update.view);
      }
      // The parse went further (background parse, scroll): headings may have appeared beyond the part parsed so far
      if (!update.docChanged && syntaxTree(update.startState) !== syntaxTree(update.state)) {
        this.refreshOutline(update.view);
      }
      if (update.docChanged && !this.isUpdatingFromModel) {
        const note = this.activeNote();
        // The quick notes are saved one by one, by their own edit (see quickNoteHandlers)
        if (!note || note.id === QUICK_NOTES_TAB_ID) return;

        // A note is titled by its first line; a file keeps its file name
        if (!this.fileDocs.isFileDoc(note.id)) {
          const title = this.notes.extractTitle(update.state.doc.toString());
          this.tabs.updateTitle(note.id, title);
        }
        this.tabs.markDirty(note.id, true);
        this.scheduleSave(note.id);
      }
    });

    const daftrTheme = EditorView.theme({
      '&': {
        height: '100%',
        background: 'var(--daftr-bg)',
        color: 'var(--daftr-text)',
        fontSize: '14px',
        fontFamily: 'var(--daftr-font-mono)',
      },
      // The right padding belongs to the content so unwrapped lines keep their gap when scrolled to the end
      '.cm-content': {
        padding: '32px 48px 32px 16px',
        minHeight: '100%',
        caretColor: 'var(--daftr-caret)',
        boxSizing: 'border-box',
      },
      '.cm-scroller': {
        fontFamily: 'var(--daftr-font-mono)',
        lineHeight: '1.65',
        overflow: 'auto',
      },
      '.cm-line': {
        padding: '0',
      },
      '.cm-gutters': {
        background: 'transparent',
        border: 'none',
        color: 'var(--daftr-text-faint)',
        userSelect: 'none',
      },
      // Numbers hug the text, right-aligned like in VS Code: the gutter and the content are centered together
      '.cm-lineNumbers .cm-gutterElement': {
        padding: '0 0 0 8px',
        // Centered on the line: the headings are taller than the text
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'flex-end',
        fontSize: '12px',
      },
      '&.cm-focused .cm-cursor': {
        borderLeftColor: 'var(--daftr-caret)',
      },
      '&.cm-focused .cm-selectionBackground, .cm-selectionBackground': {
        background: 'var(--daftr-selection)',
      },
      '.cm-activeLine': {
        background: 'rgba(var(--daftr-hover-rgb), 0.02)',
      },
    });

    // Returns true if cursor is inside a fenced code block
    function isInCodeBlock(view: EditorView): boolean {
      const pos = view.state.selection.main.head;
      let node = syntaxTree(view.state).resolveInner(pos, -1);
      while (node.parent) {
        if (node.name === 'FencedCode' || node.name === 'InlineCode') return true;
        node = node.parent;
      }
      return false;
    }

    const settings = this.settingsService.settings();
    const extensions: Extension[] = [
      history(),
      closeBrackets(),
      markdown({
        base: markdownLanguage,
        codeLanguages: languages,
      }),
      // Deleting an item of a numbered list renumbers the items below it (Enter already does when inserting one)
      orderedListRenumbering,
      editorHighlight,
      daftrTheme,
      // Colors follow the CSS variables; only CodeMirror's own light/dark base styles (search panel, tooltips…) need swapping
      this.themeCompartment.of(this.buildThemeMode()),
      markdownDecorationTheme,
      markdownDecorationPlugin,
      ...slashCommandExtensions,
      ...tableExtensions,
      tableInsertButtons,
      noteLinkCompletion({
        notes: () => this.notes.notes().filter(n => !n.tags.includes(QUICK_NOTE_TAG)),
        folders: () => this.folders.folders(),
      }),
      // Virtual keyboard: CodeMirror turns its corrections and suggestions off by default
      this.touch ? EditorView.contentAttributes.of({ spellcheck: 'true', autocorrect: 'on', autocapitalize: 'sentences' }) : [],
      drawSelection(),
      // Several cursors, like VS Code: Alt+click adds one (Ctrl+click follows links), Shift+Alt+drag selects a column
      EditorState.allowMultipleSelections.of(true),
      EditorView.clickAddsSelectionRange.of(event => event.altKey),
      rectangularSelection({ eventFilter: event => event.altKey && event.shiftKey && event.button === 0 }),
      // Ctrl+D / Ctrl+Shift+L compare accents exactly, with Match Case / Match Whole Word toggles next to the selection
      occurrenceSelection(this.occurrenceOptions, options => {
        this.occurrenceOptions = options;
      }),
      dropCursor(),
      highlightActiveLine(),
      bracketMatching(),
      // CodeMirror keeps the search state (query, highlights); the UI is the find panel of the right column
      // Matches are centered like VS Code: at the edge of the editor, a match could stay under the formatting bar
      search({ createPanel: hiddenSearchPanel, scrollToMatch: range => EditorView.scrollIntoView(range, { y: 'center' }) }),
      keymap.of([
        ...closeBracketsKeymap,
        ...defaultKeymap,
        ...historyKeymap,
        ...searchKeymap.filter(binding => !binding.run || !MULTI_CURSOR_COMMANDS.has(binding.run)),
        // On list items, Tab / Shift+Tab nest under the previous item (or go back up) and renumber the ordered lists
        { key: 'Tab', run: indentListItems, shift: outdentListItems },
        indentWithTab,
        // Enter between matching pairs inside code blocks: expand to indented block
        {
          key: 'Enter',
          run(view) {
            if (!isInCodeBlock(view)) return false;
            const sel = view.state.selection.main;
            if (!sel.empty) return false;
            const { from } = sel;
            const before = view.state.sliceDoc(from - 1, from);
            const after = view.state.sliceDoc(from, from + 1);
            const pairs: Record<string, string> = { '{': '}', '(': ')', '[': ']' };
            if (!pairs[before] || pairs[before] !== after) return false;
            const line = view.state.doc.lineAt(from);
            const indent = line.text.match(/^(\s*)/)?.[1] ?? '';
            const innerIndent = indent + '  ';
            view.dispatch({
              changes: { from, to: from, insert: `\n${innerIndent}\n${indent}` },
              selection: { anchor: from + innerIndent.length + 1 },
            });
            return true;
          }
        },
      ]),
      this.shortcutsCompartment.of(this.buildShortcutsKeymap()),
      // Reads the language at each call: what is drawn on demand (menus, tooltips, widgets) follows it
      translatorFacet.of(this.i18n.t),
      updateListener,
      this.wrapCompartment.of(this.buildWrapping(settings)),
      this.scrollbarCompartment.of(this.buildScrollbar(settings)),
      this.lineNumbersCompartment.of(this.buildLineNumbers(settings)),
      this.trailingLineCompartment.of(this.buildTrailingLine(settings)),
      linkNavigation(target => this.followLink(target)),
      cursorResync,
      keepCaretInView,
      EditorView.domEventHandlers({
        scroll: (_event, view) => {
          this.refreshActiveHeading(view);
          this.syncPreviewToEditor(view);
        },
      }),
      this.linkStatusCompartment.of(linkStatusFacet.of(this.linkStatusOf())),
      this.remoteReadOnlyCompartment.of(this.buildRemoteReadOnly()),
      // The quick notes are edited one at a time, from their hover actions: no drafts, no "/" hint, no context menu
      ...(readOnly
        ? [noteTimestamps, noteTimestampsTheme, quickNotesEditing(this.quickNoteHandlers())]
        : [draftBlocks, slashPlaceholder, this.contextMenuHandler()]),
    ];

    const state = EditorState.create({ doc: content, extensions });
    this.editorView = new EditorView({
      state,
      parent: this.editorHost.nativeElement,
    });

    const locked = readOnly || this.remoteDeletion() !== null;
    this.formattingBar.attach(this.editorView, locked);
    this.find.attach(this.editorView, locked);
    this.refreshOutline(this.editorView);

    if (readOnly) {
      this.editorView.dispatch({ effects: setTimestampBlocks.of(this.notes.quickNoteBlocks()) });
    }

    // Focus the editor
    setTimeout(() => this.editorView?.focus(), 50);
  }

  private refreshOutline(view: EditorView): void {
    this.cancelOutlineParse();
    const { headings: next, complete } = extractHeadings(view.state);
    const current = this.headings();
    const same = next.length === current.length
      && next.every((h, i) => h.from === current[i]!.from && h.text === current[i]!.text && h.level === current[i]!.level);
    if (!same) this.headings.set(next);
    this.refreshActiveHeading(view);

    // A long note is parsed slice by slice, the window handling its events in between
    if (!complete) {
      this.outlineParse = setTimeout(() => {
        this.outlineParse = null;
        if (this.editorView === view) this.refreshOutline(view);
      }, 0);
    }
  }

  private cancelOutlineParse(): void {
    if (this.outlineParse) {
      clearTimeout(this.outlineParse);
      this.outlineParse = null;
    }
  }

  private headingTop(view: EditorView, heading: Pick<OutlineHeading, 'from'>): number {
    return view.lineBlockAt(heading.from).top + view.documentPadding.top;
  }

  private refreshActiveHeading(view: EditorView): void {
    // Hidden behind the preview, the editor has no scroll: the preview tells the chapter (see followPreviewHeading)
    if (this.viewMode() === 'preview') return;

    const scroller = view.scrollDOM;
    const tops = this.headings().map(h => this.headingTop(view, h));
    const atBottom = scroller.scrollTop > 0 && scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 2;
    this.activeHeading.set(findActiveHeading(tops, scroller.scrollTop, atBottom));
  }

  /** Chapter being read in the preview shown alone. */
  protected followPreviewHeading(index: number): void {
    if (this.viewMode() === 'preview') this.activeHeading.set(index);
  }

  /** Brings the outline entry of the chapter being read into view, scrolling the outline only. */
  private revealActiveHeading(toc: HTMLElement, index: number): void {
    const item = toc.children.item(index);
    if (!item) return;

    // The padding is kept clear (the view-mode buttons are over the top of the outline)
    const style = getComputedStyle(toc);
    const origin = toc.getBoundingClientRect().top - toc.scrollTop;
    const rect = item.getBoundingClientRect();
    const view = {
      top: toc.scrollTop + parseFloat(style.paddingTop),
      bottom: toc.scrollTop + toc.clientHeight - parseFloat(style.paddingBottom),
    };
    const top = revealScrollTop(toc.scrollTop, view, { top: rect.top - origin, bottom: rect.bottom - origin });
    if (top !== toc.scrollTop) toc.scrollTop = top;
  }

  protected goToHeading(heading: OutlineHeading): void {
    this.scrollToHeading(heading, 'smooth');
  }

  /** Scrolls to the heading a link fragment designates (`#chapter`), when the page has it. */
  private goToAnchor(anchor: string, behavior: ScrollBehavior = 'smooth'): void {
    const from = this.editorView ? findHeadingByAnchor(this.editorView.state, anchor) : null;
    if (from !== null) this.scrollToHeading({ from }, behavior);
  }

  private scrollToHeading(heading: Pick<OutlineHeading, 'from'>, behavior: ScrollBehavior): void {
    const view = this.editorView;
    if (!view) return;
    view.dispatch({ selection: { anchor: heading.from } });
    view.scrollDOM.scrollTo({ top: Math.max(0, this.headingTop(view, heading) - 8), behavior });
    view.contentDOM.focus({ preventScroll: true });
    // Side by side the preview follows the editor; alone, it is brought to the heading itself
    if (this.viewMode() === 'preview') {
      this.previewScroll.set({ line: view.state.doc.lineAt(heading.from).number });
    }
  }

  private buildQuickNotesDocument(): Note {
    const now = new Date().toISOString();
    return {
      id: QUICK_NOTES_TAB_ID, uuid: '', title: QUICK_NOTES_TITLE, content: this.notes.quickNotesDocument(),
      tags: [], folderId: null, sortOrder: null, color: null, createdAt: now, updatedAt: now,
    };
  }

  private refreshQuickNotesView(document: string): void {
    const view = this.editorView;
    // A note being edited is not overwritten: the document catches up once the edit ends
    if (!view || this.activeNote()?.id !== QUICK_NOTES_TAB_ID || editingQuickNote(view.state) !== null || view.state.doc.toString() === document) {
      return;
    }
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: document },
      effects: setTimestampBlocks.of(this.notes.quickNoteBlocks()),
      // The edit guard of the quick notes only lets the edited note change
      filter: false,
    });
  }

  private quickNoteHandlers(): QuickNoteHandlers {
    return {
      save: (id, text, base) => { void this.notes.update(id, { content: text, title: this.notes.extractTitle(text), base }); },
      remove: id => { void this.notes.delete(id); },
      copy: text => { void navigator.clipboard.writeText(text); },
      convert: id => this.convertQuickNote(id),
      editEnded: () => this.refreshQuickNotesView(this.notes.quickNotesDocument()),
    };
  }

  /** Converts a quick note and opens the resulting note in a tab. */
  private convertQuickNote(id: number): void {
    void this.notes.convertQuickNote(id).then(note => {
      if (note) {
        this.tabs.openNewNote(note.id, note.title);
      }
    });
  }

  /** Id of the quick note under the pointer, null outside the quick notes document. */
  private quickNoteAt(event: MouseEvent): number | null {
    const view = this.editorView;
    if (!view || this.activeNote()?.id !== QUICK_NOTES_TAB_ID) return null;
    const pos = view.posAtCoords({ x: event.clientX, y: event.clientY }, false);
    return timestampBlocks(view.state).find(range => pos >= range.from && pos <= range.to)?.id ?? null;
  }

  private contextMenuHandler(): Extension {
    return EditorView.domEventHandlers({
      contextmenu: (event, view) => {
        // A long press selects the text, with the system's own copy and paste. A rendered table replays the event
        // (untrusted) for its menu, and the quick notes have no text to select until one is edited.
        const readsQuickNotes = this.activeNote()?.id === QUICK_NOTES_TAB_ID && editingQuickNote(view.state) === null;
        if (this.touch && event.isTrusted && !readsQuickNotes) return false;

        event.preventDefault();
        const t = this.i18n.t;
        const items: ContextMenuEntry[] = [
          { id: 'draft', label: t('editor.menu.toggleDraft'), icon: ICON_DRAFT, shortcut: this.shortcutLabel('editor.draft') },
        ];
        const quickNoteId = this.quickNoteAt(event);

        if (quickNoteId !== null) {
          items.push({ divider: true }, { id: `quick:convert:${quickNoteId}`, label: t('editor.quickNote.convert'), icon: ICON_CONVERT });
        }

        const table = this.editorView ? describeTableAtCursor(this.editorView.state) : null;

        if (table) {
          items.push({ divider: true }, ...tableMenu(t, table));
        }

        if (this.noteExport.canExport(this.activeNote()?.id ?? null)) {
          items.push({ divider: true }, noteExportMenu(t, this.noteExport.pdfAvailable, this.noteExport.filesAvailable));
        }

        this.ctxMenu.set({ items, x: event.clientX, y: event.clientY });
        return true;
      },
    });
  }

  protected onCtxAction(id: string): void {
    const view = this.editorView;
    const noteId = this.activeNote()?.id;

    if (id.startsWith('export:') && noteId !== undefined) {
      // What was typed in the last second is not saved yet: the export must include it
      void this.flushPendingSave().then(() => this.noteExport.runNoteAction(id, noteId));
    } else if (id.startsWith('quick:convert:')) {
      this.convertQuickNote(Number(id.slice('quick:convert:'.length)));
    } else if (id === 'draft' && view) {
      toggleDraft(view);
      view.focus();
    } else if (id.startsWith(TABLE_ACTION_PREFIX) && view) {
      applyTableAction(view, id.slice(TABLE_ACTION_PREFIX.length) as TableAction);
    }
  }

  /** Never in the quick notes document: its lines are notes, not a file. */
  private buildLineNumbers(settings: AppSettings): Extension {
    return settings.showLineNumbers && this.activeNote()?.id !== QUICK_NOTES_TAB_ID
      ? [lineNumbers(), EditorView.editorAttributes.of({ class: 'cm-with-numbers' })]
      : [];
  }

  /** Keeps an empty line at the end of the note while the setting is on (never in the read-only overlay document). */
  private buildTrailingLine(settings: AppSettings): Extension {
    if (!settings.trailingLine) return [];
    const NEWLINE = String.fromCharCode(10);
    return EditorState.transactionFilter.of(tr => {
      const length = tr.newDoc.length;
      if (!tr.docChanged || tr.startState.readOnly || tr.newDoc.sliceString(Math.max(0, length - 1)) === NEWLINE) return tr;
      return [tr, { changes: { from: length, insert: NEWLINE }, selection: tr.newSelection, sequential: true }];
    });
  }

  private buildWrapping(settings: AppSettings): Extension {
    return settings.wordWrap ? EditorView.lineWrapping : [];
  }

  private buildScrollbar(settings: AppSettings): Extension {
    return settings.hideScrollbar ? hiddenScrollbar : [];
  }

  /** Ctrl+click on a link (or a click in the preview): a note (by `note://` or by path) opens in a tab, a web address in the browser. */
  protected followLink(target: string): void {
    const anchor = linkAnchor(target);

    // `#chapter`: a heading of the page itself
    if (target.trim().startsWith('#')) {
      if (anchor) this.goToAnchor(anchor);
      return;
    }

    // In a collection file, relative links lead to the other files of the collection
    const file = this.fileDocs.refFor(this.activeNote()?.id ?? null);
    const relative = file && !/^[a-z][a-z0-9+.-]*:/i.test(target.trim()) ? resolveRelativeLink(file.path, target) : null;
    const samePage = relative?.kind === 'file' && relative.path.toLowerCase() === file?.path.toLowerCase();

    // The file already open (`./this.md#chapter`) would not be reloaded, so the anchor is reached right here
    if (samePage && anchor) {
      this.goToAnchor(anchor);
      return;
    }

    if (file && relative !== null) {
      if (anchor) {
        this.carriedAnchor = { anchor, at: Date.now() };
      }
      this.openCollectionTarget(file.root, relative);
      return;
    }

    const noteUrl = parseNoteUrl(target);
    const notes = this.notes.notes();

    if (noteUrl === null && /^https?:\/\//i.test(target.trim())) {
      void this.bridge.openExternal(target.trim());
      return;
    }

    let note: Note | null | undefined;

    if (noteUrl === null) {
      const noteId = createLinkResolver(notes.filter(n => !n.tags.includes(QUICK_NOTE_TAG)), this.folders.folders())(target);
      note = notes.find(n => n.id === noteId);
    }
    else {
      note = createNoteUrlResolver(notes)(noteUrl);
    }

    if (note) {
      this.tabs.openNote(note.id, note.title);
    }
  }

  /**
   * The chapter named by a link just followed (`guide.md#install`), once: the file it opens scrolls to it. A stale one
   * (the link opened nothing new) is ignored.
   */
  private takeCarriedAnchor(): string | null {
    const carried = this.carriedAnchor;
    this.carriedAnchor = null;

    return carried && Date.now() - carried.at < CARRIED_ANCHOR_MS ? carried.anchor : null;
  }

  /** Files and folders of a loaded folder collection, `null` until its tree is read. */
  private collectionIndex(root: string): CollectionIndex | null {
    const state = this.collections.states().find(candidate => candidate.collection.path === root);
    const loaded = state?.status === 'ready' && state.collection.kind === 'folder';
    return loaded ? indexCollection(state.tree) : null;
  }

  /** A file opens in a tab; a folder opens its index.md or README.md, or is shown in the sidebar when it has none. */
  private openCollectionTarget(root: string, target: CollectionTarget): void {
    if (target.kind === 'file') {
      this.collections.open({ root, path: target.path });
      return;
    }
    const index = this.collectionIndex(root);
    const page = index ? folderPage(index, target.path) : null;

    if (page) {
      this.collections.open({ root, path: page });
    } else {
      this.collections.revealFolder(root, index?.folders.get(target.path.toLowerCase()) ?? target.path);
    }
  }

  private buildThemeMode(): Extension {
    return EditorView.darkTheme.of(this.themeService.kind() === 'dark');
  }

  /** Formatting/save bindings use the accelerators configured in the settings (reconfigured live, see constructor). */
  private buildShortcutsKeymap(): Extension {
    const keyFor = (id: string): string => acceleratorToCodeMirrorKey(this.settingsService.appShortcuts()[id] ?? '');
    // High precedence: the default keymap must not take a combination the user gave to one of these
    return Prec.high(keymap.of([
      {
        key: keyFor('editor.draft'),
        run: (view) => toggleDraft(view),
      },
      {
        key: keyFor('editor.selectNextMatch'),
        run: selectNextMatch,
        preventDefault: true,
      },
      {
        key: keyFor('editor.selectAllMatches'),
        run: selectAllMatches,
        preventDefault: true,
      },
      {
        key: keyFor('editor.bold'),
        run: (view) => this.wrapSelection(view, '**', '**'),
      },
      {
        key: keyFor('editor.italic'),
        run: (view) => this.wrapSelection(view, '*', '*'),
      },
      {
        key: keyFor('editor.link'),
        run: (view) => {
          insertLink(view);
          return true;
        },
      },
      {
        key: keyFor('editor.pasteRaw'),
        run: (view) => {
          void this.pasteRaw(view);
          return true;
        },
        preventDefault: true,
      },
      {
        key: keyFor('editor.save'),
        run: (view) => {
          const note = this.activeNote();
          if (!note) return true;
          this.cancelPendingSave();
          formatTableAtCursor(view);
          this.saveNote(note.id, view.state.doc.toString());
          return true;
        },
      },
    ]));
  }

  /** Ctrl+Shift+V: the clipboard text inserted as is, without the conversions of a paste (spreadsheet cells to a table). */
  private async pasteRaw(view: EditorView): Promise<void> {
    if (view.state.readOnly) {
      return;
    }

    let text: string | null;

    try {
      text = await this.bridge.readClipboardText();
    } catch (err) {
      console.error('[Editor] Failed to read the clipboard:', err);
      return;
    }

    // The note may have been closed or switched while the clipboard was read
    if (!text || this.editorView !== view) {
      return;
    }

    view.dispatch(view.state.replaceSelection(text), { userEvent: 'input.paste', scrollIntoView: true });
  }

  private wrapSelection(view: EditorView, before: string, after: string): boolean {
    view.dispatch(wrapRanges(view.state, before, after));
    return true;
  }

  private async saveNote(id: number, content: string): Promise<void> {
    // A note deleted on another device takes no more edits until restored
    if (id === QUICK_NOTES_TAB_ID || this.remoteDeletions.has(id)) return;
    const file = this.fileDocs.refFor(id);

    if (file) {
      await this.saveFile(id, file, content);
      return;
    }

    const title = this.notes.extractTitle(content);
    const previousTitle = this.notes.notes().find(n => n.id === id)?.title;
    const open = this.activeNote();
    // Built on the text loaded, saved or merged last: the backend keeps what changed since (another device's edit)
    const base = open?.id === id ? open.content : undefined;
    const save = ++this.saveCount;
    // The next save is built on this one
    this.activeNote.update(n => (n?.id === id ? { ...n, title, content } : n));
    this.savesInFlight++;

    try {
      const stored = await this.queueWrite(() => this.notes.update(id, { content, title, base }));

      if (previousTitle !== undefined && previousTitle !== title) {
        this.linkRename.notifyTitleChanged(id, previousTitle);
      }

      this.tabs.markDirty(id, false);
      this.tabs.updateTitle(id, title);

      // The stored text has the changes made elsewhere meanwhile; after a newer save, its answer brings them
      if (stored && save === this.saveCount) {
        this.mergeStoredNote(stored);
      }
    } catch (err) {
      console.error('[Editor] Failed to save note:', err);

      // Not written: the next save is built on the text stored before
      if (save === this.saveCount && base !== undefined) {
        this.activeNote.update(n => (n?.id === id && n.content === content ? { ...n, content: base } : n));
      }
    } finally {
      this.savesInFlight--;
      this.refreshAfterSaves();
    }
  }

  private queueWrite<T>(write: () => Promise<T>): Promise<T> {
    const written = this.writeQueue.then(write);
    this.writeQueue = written.catch(() => undefined);
    return written;
  }

  /** A collection file shown as a note; unreadable (moved, deleted), it opens empty with a banner. */
  private async buildFileDocument(id: number, file: CollectionFileRef): Promise<Note> {
    let content = '';

    try {
      content = await this.collections.read(file);
      this.fileContentOnDisk = content;
    } catch {
      this.fileContentOnDisk = null;
      this.fileBanner.set({ kind: 'unreadable', path: file.path, error: '' });
    }

    return { id, uuid: '', title: baseName(file.path), content, tags: [], folderId: null, sortOrder: null, color: null, createdAt: '', updatedAt: '' };
  }

  private async saveFile(id: number, file: CollectionFileRef, content: string): Promise<void> {
    try {
      this.fileContentOnDisk = content;
      await this.collections.write(file, content);
      this.tabs.markDirty(id, false);
      this.activeNote.update(n => (n ? { ...n, content } : n));
    } catch (err) {
      this.fileContentOnDisk = null;
      this.fileBanner.set({ kind: 'unsaved', path: file.path, error: err instanceof Error ? err.message : String(err) });
    }
  }

  /** The open note changed outside the editor (an AI through the MCP server, another device): its changes are merged in. */
  private onExternalNoteChange(notes: readonly Note[]): void {
    const open = this.activeNote();

    if (!open || open.id === QUICK_NOTES_TAB_ID || this.fileDocs.isFileDoc(open.id)) {
      return;
    }

    const stored = notes.find(n => n.id === open.id);

    // The list may have been read before one of our saves landed: the note is read again rather than trusted
    if (stored && stored.content !== open.content) {
      void this.refreshOpenNote();
    }
  }

  /** Reads the open note again and merges it; while a save is in flight, once it is answered. */
  private async refreshOpenNote(): Promise<void> {
    const open = this.activeNote();

    if (!open || open.id === QUICK_NOTES_TAB_ID || this.fileDocs.isFileDoc(open.id)) {
      return;
    }

    const save = this.saveCount;
    const busy = this.savesInFlight > 0;
    const stored = busy ? null : await this.bridge.getNoteById(open.id);
    this.mergeReadNote(stored, save, busy);
  }

  /**
   * Merges the open note read when `save` saves had started (`busy`: one was in flight). A read that a save may have
   * overtaken is dropped: a save started during the read answers with a newer text, and one in flight before it may
   * have been written before the change, hence a new read once the saves are answered.
   */
  private mergeReadNote(stored: Note | null, save: number, busy: boolean): void {
    if (busy) {
      this.refreshPending = true;
      this.refreshAfterSaves();
    }
    else if (stored && save === this.saveCount) {
      this.mergeStoredNote(stored);
    }
  }

  private refreshAfterSaves(): void {
    if (this.savesInFlight === 0 && this.refreshPending) {
      this.refreshPending = false;
      void this.refreshOpenNote();
    }
  }

  /**
   * Brings the stored version of the open note into the editor as a minimal transaction (cursors and selections
   * mapped, outside the undo history), rebased over the edits not saved yet: those are kept, then saved over it.
   */
  private mergeStoredNote(stored: Note): void {
    const open = this.activeNote();
    const view = this.editorView;

    // Nothing new since loaded, saved or merged
    if (!open || !view || open.id !== stored.id || stored.content === open.content) {
      return;
    }

    const spec = remoteTransaction(view.state, open.content, stored.content);

    if (spec) {
      this.isUpdatingFromModel = true;
      view.dispatch(spec);
      this.isUpdatingFromModel = false;
    }

    const merged = view.state.doc.toString();
    this.activeNote.set(stored);
    this.tabs.updateTitle(stored.id, this.notes.extractTitle(merged));

    if (merged === stored.content) {
      this.cancelPendingSave();
      this.tabs.markDirty(stored.id, false);
    }
    else {
      this.tabs.markDirty(stored.id, true);
      this.scheduleSave(stored.id);
    }
  }

  /** Saves the open note after the debounce, with the text it has then (a merged change included). */
  private scheduleSave(id: number): void {
    this.cancelPendingSave();
    this.saveDebounce = setTimeout(() => {
      this.saveDebounce = null;
      const view = this.editorView;

      if (view && this.activeNote()?.id === id) {
        void this.saveNote(id, view.state.doc.toString());
      }
    }, SAVE_DEBOUNCE_MS);
  }

  private cancelPendingSave(): void {
    if (this.saveDebounce) {
      clearTimeout(this.saveDebounce);
      this.saveDebounce = null;
    }
  }

  /**
   * Notes changed by another device. In the open tabs of the active profile: the open note gets the changes (and
   * "Changed on <device>"), a note deleted there turns read-only with "Restore". The lists reload by `notes:changed`.
   */
  private async onNotesSynced(event: NotesSynced): Promise<void> {
    if (!event.active || event.uuids.length === 0) {
      return;
    }

    const changed = new Set(event.uuids);
    // Read before the lists reload: a deleted note leaves them
    const touched = this.notes.notes().filter(note => changed.has(note.uuid) && this.tabs.isOpen(note.id));

    for (const known of touched) {
      const save = this.saveCount;
      const busy = this.savesInFlight > 0;
      const stored = await this.bridge.getNoteById(known.id);
      const isOpen = this.activeNote()?.id === known.id;

      if (stored === null) {
        this.markRemotelyDeleted(isOpen ? this.shownNote() ?? known : known, event.deviceName);
      }
      else if (isOpen) {
        this.mergeReadNote(stored, save, busy);
        this.showRemoteChange(event.deviceName);
      }
      else {
        this.tabs.updateTitle(stored.id, stored.title);
      }
    }
  }

  /** The open note with the text the editor shows (unsaved edits included). */
  private shownNote(): Note | null {
    const open = this.activeNote();
    const view = this.editorView;

    return open && view ? { ...open, content: view.state.doc.toString() } : open;
  }

  private markRemotelyDeleted(note: Note, deviceName: string | null): void {
    const deletion: RemoteDeletion = { note, deviceName };
    this.remoteDeletions.set(note.id, deletion);

    if (this.activeNote()?.id !== note.id) {
      return;
    }

    // The edits not saved yet stay shown, and come back with "Restore"
    this.cancelPendingSave();
    this.hideRemoteChange();
    this.remoteDeletion.set(deletion);
    this.applyRemoteReadOnly();
  }

  /** "Restore" on a note deleted on another device: it comes back here, and everywhere with the next sync. */
  protected async restoreNote(): Promise<void> {
    const deletion = this.remoteDeletion();

    if (!deletion) {
      return;
    }

    const id = deletion.note.id;
    this.restoreError.set(null);

    try {
      const restored = await this.bridge.restoreNote(id);
      this.remoteDeletions.delete(id);

      if (this.activeNote()?.id === id) {
        this.remoteDeletion.set(null);
        this.applyRemoteReadOnly();
      }

      if (restored) {
        // Known as stored before the lists reload: what the editor shows (edits not saved when the note was deleted)
        // is then saved over it, never replaced by it
        this.activeNote.update(open => (open?.id === id ? { ...open, content: restored.content } : open));
        this.saveShownIfChanged(restored);
      }

      await this.notes.loadAll();
    }
    catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      this.restoreError.set(this.i18n.t('sync.editor.restoreFailed', { message }));
    }
  }

  /** The editor shows another text than the stored one: saved after the usual debounce. */
  private saveShownIfChanged(stored: Note): void {
    const view = this.editorView;

    if (view && this.activeNote()?.id === stored.id && view.state.doc.toString() !== stored.content) {
      this.tabs.markDirty(stored.id, true);
      this.scheduleSave(stored.id);
    }
  }

  protected deletionLabel(deletion: RemoteDeletion): string {
    return remoteDeletionLabel(deletion.deviceName, this.i18n.language());
  }

  private showRemoteChange(deviceName: string | null): void {
    this.hideRemoteChange();
    this.remoteChange.set(remoteChangeLabel(deviceName, this.i18n.language()));
    this.remoteChangeTimer = setTimeout(() => this.hideRemoteChange(), REMOTE_CHANGE_BADGE_MS);
  }

  private hideRemoteChange(): void {
    if (this.remoteChangeTimer) {
      clearTimeout(this.remoteChangeTimer);
      this.remoteChangeTimer = null;
    }

    this.remoteChange.set(null);
  }

  /** Read-only while the open note is deleted on another device. */
  private buildRemoteReadOnly(): Extension {
    return this.remoteDeletion() ? EditorState.readOnly.of(true) : [];
  }

  private applyRemoteReadOnly(): void {
    const view = this.editorView;

    if (!view) {
      return;
    }

    view.dispatch({ effects: this.remoteReadOnlyCompartment.reconfigure(this.buildRemoteReadOnly()) });
    const locked = this.remoteDeletion() !== null;
    this.formattingBar.attach(view, locked);
    this.find.attach(view, locked);
  }

  /** The open file changed on disk: reloaded when it holds no unsaved edit, otherwise the user chooses. */
  private async onDiskChange(change: { root: string; paths: string[] } | null): Promise<void> {
    const note = this.activeNote();
    const file = this.fileDocs.refFor(note?.id ?? null);

    if (!change || !note || !file || change.root !== file.root || !change.paths.includes(file.path)) {
      return;
    }

    const content = await this.collections.read(file).catch(() => null);

    // Our own save, or nothing new
    if (content === null || content === this.fileContentOnDisk || content === this.editorView?.state.doc.toString()) {
      return;
    }

    const dirty = this.tabs.tabs().find(tab => tab.noteId === note.id)?.isDirty ?? false;

    if (dirty) {
      this.fileBanner.set({ kind: 'conflict', path: file.path, error: '' });
    } else {
      this.replaceContent(content);
    }
  }

  protected async reloadFromDisk(): Promise<void> {
    const file = this.fileDocs.refFor(this.activeNote()?.id ?? null);
    this.fileBanner.set(null);

    if (file) {
      if (this.saveDebounce) {
        clearTimeout(this.saveDebounce);
        this.saveDebounce = null;
      }
      this.replaceContent(await this.collections.read(file));
      this.tabs.markDirty(this.activeNote()?.id ?? 0, false);
    }
  }

  /** Puts the disk content in the editor without it counting as an edit to save. */
  private replaceContent(content: string): void {
    const view = this.editorView;

    if (!view) {
      return;
    }

    this.fileContentOnDisk = content;
    const spec = reloadTransaction(view.state, content);

    if (spec) {
      this.isUpdatingFromModel = true;
      view.dispatch(spec);
      this.isUpdatingFromModel = false;
    }

    this.activeNote.update(n => (n ? { ...n, content } : n));
  }

  /** Ctrl+F (find only) / Ctrl+H (with replace), searching for the selected text. */
  openSearch(withReplace = false): void {
    // Shown alone, the preview's selection only: the hidden editor's one is a leftover
    const fromPreview = this.preview?.selectedText() || (this.viewMode() === 'preview' ? '' : undefined);
    this.find.open(withReplace, fromPreview);
  }

  /** Text selected in the preview, or else in the editor (Ctrl+Shift+F searches all the notes for it). */
  selectedText(): string {
    const fromPreview = this.preview?.selectedText() ?? '';

    if (fromPreview || this.viewMode() === 'preview' || !this.editorView) {
      return fromPreview;
    }

    return selectedSearchText(this.editorView.state);
  }

  closeSearch(): void {
    this.find.close();
  }

  focusEditor(): void {
    this.editorView?.focus();
  }
}
