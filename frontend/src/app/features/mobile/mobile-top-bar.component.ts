import { ChangeDetectionStrategy, Component, computed, inject, input, output } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { QUICK_NOTES_TAB_ID } from '../../core/models/note.model';
import { CompactLayoutService } from '../../core/services/compact-layout.service';
import { HomeTitleService } from '../../core/services/home-title.service';
import { PaletteService } from '../../core/services/palette.service';
import { TabsService } from '../../core/services/tabs.service';
import type { EditorViewMode } from '../../core/models/editor.model';
import { noteDisplayTitle } from '../../core/utils/note-title.util';

/** Top bar of a phone: the navigation on the home page; the way back, the view mode and the actions on a note. */
@Component({
  selector: 'app-mobile-top-bar',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (onHome()) {
      <button type="button" class="bar-btn" [attr.aria-label]="i18n.t('workspace.mobile.menu')" (click)="layout.setDrawer(true)">
        <svg width="22" height="22" viewBox="0 0 24 24"><path d="M4 6h16M4 12h16M4 18h16"/></svg>
      </button>
      <h1 class="bar-title home">{{ homeTitle() }}</h1>
    } @else {
      <button type="button" class="bar-btn" [attr.aria-label]="i18n.t('workspace.mobile.back')" (click)="tabs.goHome()">
        <svg width="22" height="22" viewBox="0 0 24 24"><path d="m15 18-6-6 6-6"/></svg>
      </button>
      <h1 class="bar-title">{{ noteTitle() }}</h1>
      @if (viewMode() === 'preview' && hasOutline()) {
        <button type="button" class="bar-btn" [attr.aria-label]="i18n.t('editor.toc.label')" (click)="layout.setOutline(true)">
          <svg width="20" height="20" viewBox="0 0 24 24"><path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"/></svg>
        </button>
      }
      <div class="modes" role="group" [attr.aria-label]="i18n.t('editor.viewMode.label')">
        <button type="button" [class.active]="viewMode() !== 'preview'" [attr.aria-pressed]="viewMode() !== 'preview'" [attr.aria-label]="i18n.t('editor.viewMode.source')" (click)="viewModeChange.emit('source')">
          <svg width="16" height="16" viewBox="0 0 24 24"><path d="m16 18 6-6-6-6M8 6l-6 6 6 6"/></svg>
        </button>
        <button type="button" [class.active]="viewMode() === 'preview'" [attr.aria-pressed]="viewMode() === 'preview'" [attr.aria-label]="i18n.t('editor.viewMode.preview')" (click)="viewModeChange.emit('preview')">
          <svg width="16" height="16" viewBox="0 0 24 24"><path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/></svg>
        </button>
      </div>
    }
    <button type="button" class="bar-btn" [attr.aria-label]="i18n.t('workspace.mobile.tabs')" (click)="layout.setTabs(true)">
      <span class="tab-count">{{ tabs.tabs().length }}</span>
    </button>
    @if (onHome()) {
      <button type="button" class="bar-btn" [attr.aria-label]="i18n.t('common.search')" (click)="palette.open('search')">
        <svg width="20" height="20" viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.9-3.9"/></svg>
      </button>
    }
    @if (onHome() || hasActions()) {
      <button type="button" class="bar-btn" [attr.aria-label]="i18n.t('workspace.mobile.more')" (click)="openActions($event)">
        <svg width="20" height="20" viewBox="0 0 24 24" class="dots"><circle cx="12" cy="5" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="12" cy="19" r="1.6"/></svg>
      </button>
    }
  `,
  styles: [`
    :host {
      display: flex;
      align-items: center;
      flex-shrink: 0;
      height: 56px;
      padding: 0 4px;
      background: var(--daftr-bg);
      border-bottom: 1px solid var(--daftr-border-subtle);
      color: var(--daftr-text-strong);
      font-family: system-ui, sans-serif;
      user-select: none;
    }
    button { border: none; background: none; color: inherit; padding: 0; font: inherit; }
    svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
    svg.dots { fill: currentColor; stroke: none; }
    .bar-btn { display: flex; align-items: center; justify-content: center; flex: none; width: 44px; height: 48px; border-radius: 12px; }
    .bar-btn:active { background: rgba(var(--daftr-hover-rgb), 0.08); }
    .bar-title { flex: 1; min-width: 0; margin: 0; padding: 0 4px; font-size: 17px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .bar-title.home { font-size: 20px; font-weight: 700; }
    .modes { display: flex; flex: none; height: 28px; padding: 2px; box-sizing: border-box; border-radius: 8px; background: rgba(var(--daftr-hover-rgb), 0.08); }
    .modes button { display: flex; align-items: center; justify-content: center; position: relative; width: 34px; height: 24px; border-radius: 6px; color: var(--daftr-text-soft); }
    /* The finger gets the whole height of the bar */
    .modes button::before { content: ''; position: absolute; inset: -12px 0; }
    .modes button.active { background: color-mix(in srgb, var(--daftr-bg-menu) 86%, #fff); color: var(--daftr-accent-text); box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25); }
    .tab-count {
      display: flex; align-items: center; justify-content: center;
      min-width: 28px; height: 28px; padding: 0 4px; box-sizing: border-box;
      border: 2px solid currentColor; border-radius: 8px; font-size: 13px; font-weight: 700;
    }
  `],
})
export class MobileTopBarComponent {
  protected readonly i18n = inject(I18nService);
  protected readonly layout = inject(CompactLayoutService);
  protected readonly palette = inject(PaletteService);
  protected readonly tabs = inject(TabsService);
  protected readonly homeTitle = inject(HomeTitleService).title;

  readonly viewMode = input<EditorViewMode>('source');
  readonly hasOutline = input(false);
  readonly viewModeChange = output<EditorViewMode>();

  protected readonly onHome = computed(() => this.tabs.activeNoteId() === null);
  /** The quick notes document gathers other notes: it has no actions of its own. */
  protected readonly hasActions = computed(() => (this.tabs.activeNoteId() ?? -1) >= 0 && this.tabs.activeNoteId() !== QUICK_NOTES_TAB_ID);
  protected readonly noteTitle = computed(() => {
    const tab = this.tabs.tabs()[this.tabs.activeIndex()];
    if (!tab) {
      return '';
    }
    return tab.noteId === QUICK_NOTES_TAB_ID ? this.i18n.t('common.quickNotes') : noteDisplayTitle(tab.title, this.i18n.t);
  });

  protected openActions(event: MouseEvent): void {
    const noteId = this.tabs.activeNoteId();

    if (noteId === null) {
      this.palette.open('command');
    } else {
      this.layout.requestNoteMenu({ noteId, x: event.clientX, y: event.clientY });
    }
  }
}
