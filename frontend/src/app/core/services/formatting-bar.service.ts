import { Injectable, computed, inject, signal } from '@angular/core';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { FormatId } from '../models/formatting-bar.model';
import { detectActiveFormats } from '../../shared/codemirror/formatting-commands';
import { linkTargetAtCaret } from '../../shared/codemirror/link-navigation';
import { TableCursorInfo, describeTableAtCursor } from '../../shared/codemirror/table-extension';
import { SettingsService } from './settings.service';
import { ViewportService } from './viewport.service';

function sameFormats(a: ReadonlySet<FormatId>, b: ReadonlySet<FormatId>): boolean {
  return a.size === b.size && [...a].every(id => b.has(id));
}

/** Preferences of the formatting bar (kept in the settings) and the editor it acts on. */
@Injectable({ providedIn: 'root' })
export class FormattingBarService {
  private readonly settingsService = inject(SettingsService);
  private readonly viewport = inject(ViewportService);
  private readonly compact = this.viewport.compact;
  private readonly _view = signal<EditorView | null>(null);
  private readonly _readOnly = signal(false);
  private readonly _activeFormats = signal<ReadonlySet<FormatId>>(new Set(), { equal: sameFormats });
  private readonly _previewOnly = signal(false);

  /** false: the user does not want the bar at all. */
  readonly visible = computed(() => this.settingsService.settings().formattingBarEnabled);
  readonly mode = computed(() => (this.compact() ? 'full' : this.settingsService.settings().formattingBarMode));
  readonly style = computed(() => (this.compact() ? 'pinned' : this.settingsService.settings().formattingBarStyle));
  /** On a phone, always above the keyboard. */
  readonly position = computed(() => (this.compact() ? 'bottom' : this.settingsService.settings().formattingBarPosition));

  private readonly _link = signal<string | null>(null);
  private readonly _table = signal<TableCursorInfo | null>(null);
  private followLink: (target: string) => void = () => undefined;

  readonly activeFormats = this._activeFormats.asReadonly();
  /** On a phone or a tablet, what the caret is in: the bar then offers its actions, reached by Ctrl+click and right click on a PC. */
  readonly link = this._link.asReadonly();
  readonly table = this._table.asReadonly();
  /** The note is shown rendered only (no source): there is nothing to format, the bar is hidden. */
  readonly previewOnly = this._previewOnly.asReadonly();
  /** The notes sent from the overlay are shown read-only: nothing to format. */
  readonly canEdit = computed(() => this._view() !== null && !this._readOnly());

  toggle(): void {
    void this.settingsService.update({ formattingBarEnabled: !this.visible() });
  }

  /** Called by the editor each time it creates (or drops, with null) its CodeMirror view. */
  attach(view: EditorView | null, readOnly = false): void {
    this._view.set(view);
    this._readOnly.set(readOnly);
    this._activeFormats.set(view ? detectActiveFormats(view.state) : new Set());
    this.refreshContext(view?.state ?? null);
  }

  /** The editor knows where the links of its note lead. */
  onFollowLink(follow: (target: string) => void): void {
    this.followLink = follow;
  }

  openLink(): void {
    const target = this._link();
    if (target !== null) this.followLink(target);
  }

  /** Called on every selection or document change of the editor. */
  refresh(state: EditorState): void {
    this._activeFormats.set(detectActiveFormats(state));
    this.refreshContext(state);
  }

  private refreshContext(state: EditorState | null): void {
    if (this.viewport.mobile) {
      this._link.set(state && linkTargetAtCaret(state));
      this._table.set(state && describeTableAtCursor(state));
    }
  }

  /** Called by the editor when its view mode changes. */
  setPreviewOnly(previewOnly: boolean): void {
    this._previewOnly.set(previewOnly);
  }

  run(execute: (view: EditorView) => void): void {
    const view = this._view();
    if (view && this.canEdit()) execute(view);
  }
}
