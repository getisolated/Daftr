import {
  ChangeDetectionStrategy, Component, DestroyRef, ElementRef, Injector, afterNextRender, computed, effect, inject, signal,
} from '@angular/core';
import { TableAction, applyTableAction, moveToCell } from '../../shared/codemirror/table-extension';
import { redo, undo } from '@codemirror/commands';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { I18nService } from '../../core/i18n/i18n.service';
import { FormattingBarService } from '../../core/services/formatting-bar.service';
import { SettingsService } from '../../core/services/settings.service';
import { ViewportService } from '../../core/services/viewport.service';
import { TranslationKey } from '../../core/i18n/translations';
import { shouldCondense } from '../../core/utils/formatting-bar.util';
import { FORMATTING_BAR_GROUPS, FORMAT_ACTIONS, FormatAction } from '../../shared/codemirror/formatting-commands';
import {
  FormatId, FormattingBarGroup, FormattingBarGroupId, FormattingBarItem, HEADING_FORMATS, HeadingFormat,
} from '../../core/models/formatting-bar.model';
import { SelectComponent, SelectOption, SelectPlacement } from '../../shared/ui/select.component';

/** Shortcuts already bound in the editor, shown in the tooltips. */
const SHORTCUT_IDS: Partial<Record<FormatId, string>> = { bold: 'editor.bold', italic: 'editor.italic', link: 'editor.link' };

/** Labels of the heading drop-down once closed in a vertical bar, where only a few characters fit. */
const HEADING_SHORT_LABELS: Record<HeadingFormat, string> = {
  paragraph: 'P', h1: 'H1', h2: 'H2', h3: 'H3', h4: 'H4', h5: 'H5', h6: 'H6',
};

type CondensedGroupId = Exclude<FormattingBarGroupId, 'heading'>;

/** Name of each group once condensed into a drop-down. */
const GROUP_LABEL_KEYS: Record<CondensedGroupId, TranslationKey> = {
  text: 'editor.formatBar.group.text',
  insert: 'editor.formatBar.group.insert',
  blocks: 'editor.formatBar.group.blocks',
  lists: 'editor.formatBar.group.lists',
};

const STROKE = 'stroke="currentColor" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round"';

/** Icon of each condensed group in a vertical bar, where only icons fit. */
const GROUP_ICONS: Record<CondensedGroupId, string> = {
  text: '<text x="1" y="18" font-size="15" font-weight="700" fill="currentColor">A</text>'
    + '<text x="13" y="18" font-size="12" font-style="italic" fill="currentColor">a</text>',
  insert: `<path d="M12 5v14M5 12h14" ${STROKE}/>`,
  blocks: `<g ${STROKE}><rect x="3" y="4" width="18" height="7" rx="1.5"/><rect x="3" y="13" width="18" height="7" rx="1.5"/></g>`,
  lists: `<path d="M9 6h12M9 12h12M9 18h12M4 6h.01M4 12h.01M4 18h.01" ${STROKE} stroke-width="2.4"/>`,
};

interface TableTool {
  action: TableAction;
  labelKey: TranslationKey;
  icon: string;
}

const TABLE_TOOLS: TableTool[] = [
  { action: 'addRow', labelKey: 'editor.menu.table.insertRowBelow', icon: 'M4 4h16v7H4zM12 14.5v6M9 17.5h6' },
  { action: 'addColumn', labelKey: 'editor.menu.table.insertColumnRight', icon: 'M4 4h7v16H4zM17.5 9v6M14.5 12h6' },
  { action: 'deleteRow', labelKey: 'editor.menu.table.deleteRow', icon: 'M4 4h16v7H4zM9 17.5h6' },
  { action: 'deleteColumn', labelKey: 'editor.menu.table.deleteColumn', icon: 'M4 4h7v16H4zM14.5 12h6' },
  { action: 'alignLeft', labelKey: 'editor.menu.table.alignLeft', icon: 'M4 6h16M4 12h9M4 18h13' },
  { action: 'alignCenter', labelKey: 'editor.menu.table.alignCenter', icon: 'M4 6h16M7.5 12h9M5.5 18h13' },
  { action: 'alignRight', labelKey: 'editor.menu.table.alignRight', icon: 'M4 6h16M11 12h9M7 18h13' },
];

function isFormat(item: FormattingBarItem): item is FormatId {
  return item !== 'heading';
}

/**
 * Length of the buttons along the axis of the bar, with its padding: what it needs, whatever the room it is given
 * (`scrollWidth` would only be the room itself as long as everything fits).
 */
function contentLength(bar: HTMLElement, style: CSSStyleDeclaration, vertical: boolean): number {
  const rects = Array.from(bar.children, child => child.getBoundingClientRect());
  if (rects.length === 0) {
    return 0;
  }
  const px = (value: string): number => Number.parseFloat(value) || 0;
  const start = Math.min(...rects.map(rect => (vertical ? rect.top : rect.left)));
  const end = Math.max(...rects.map(rect => (vertical ? rect.bottom : rect.right)));
  const padding = vertical ? px(style.paddingTop) + px(style.paddingBottom) : px(style.paddingLeft) + px(style.paddingRight);
  return Math.ceil(end - start + padding);
}

@Component({
  selector: 'app-formatting-bar',
  standalone: true,
  imports: [SelectComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    role: 'toolbar',
    '[attr.aria-label]': 'i18n.t("editor.formatBar.label")',
    '[attr.aria-orientation]': 'vertical() ? "vertical" : "horizontal"',
    '[attr.data-mode]': 'bar.mode()',
    '[attr.data-style]': 'bar.style()',
    '[attr.data-position]': 'bar.position()',
    '[class.condensed]': 'condensed()',
    '[class.disabled]': '!bar.canEdit()',
    // A click on the bar must not take the focus (nor the selection) away from the editor
    '(mousedown)': '$event.preventDefault()',
  },
  template: `
    @if (bar.link() !== null) {
      @if (compact()) {
        <button type="button" class="link-open" tabindex="-1" (click)="bar.openLink()">{{ i18n.t('editor.link.open') }}</button>
      } @else {
        <button type="button" class="tool" [title]="i18n.t('editor.link.open')" [attr.aria-label]="i18n.t('editor.link.open')" tabindex="-1" (click)="bar.openLink()">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6"/></svg>
        </button>
      }
      <span class="separator" aria-hidden="true"></span>
    }
    @if (compact()) {
      <div class="group" role="group">
        <button type="button" class="tool" [attr.aria-label]="i18n.t('editor.formatBar.undo')" [disabled]="!bar.canEdit()" tabindex="-1" (click)="undo()">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14 4 9l5-5"/><path d="M4 9h10a6 6 0 0 1 0 12h-3"/></svg>
        </button>
        <button type="button" class="tool" [attr.aria-label]="i18n.t('editor.formatBar.redo')" [disabled]="!bar.canEdit()" tabindex="-1" (click)="redo()">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m15 14 5-5-5-5"/><path d="M20 9H10a6 6 0 0 0 0 12h3"/></svg>
        </button>
      </div>
      <span class="separator" aria-hidden="true"></span>
    }
    @if (bar.table(); as table) {
      <div class="group" role="group" [attr.aria-label]="i18n.t('editor.formatBar.table')">
        <button type="button" class="tool" [attr.aria-label]="i18n.t('editor.formatBar.nextCell')" [disabled]="!bar.canEdit()" tabindex="-1" (click)="nextCell()">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path [attr.d]="'M4 12h12M11 7l5 5-5 5M20 5v14'"/></svg>
        </button>
        @for (tool of tableTools; track tool.action) {
          <button type="button" class="tool" [attr.aria-label]="i18n.t(tool.labelKey)" tabindex="-1" (click)="applyTable(tool.action)"
            [disabled]="!bar.canEdit() || (tool.action === 'deleteRow' && table.row === 0) || (tool.action === 'deleteColumn' && table.columnCount <= 1)">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path [attr.d]="tool.icon"/></svg>
          </button>
        }
      </div>
      <span class="separator" aria-hidden="true"></span>
    }
    @for (group of groups(); track group.id) {
      @if ($index > 0 && !condensed()) {
        <span class="separator" aria-hidden="true"></span>
      }
      <div class="group" role="group">
        @if (condensed() && group.id !== 'heading') {
          <!-- Narrow window: the whole group in one drop-down, named (horizontal) or drawn as an icon (vertical) -->
          <app-select
            class="group-select"
            [title]="groupLabel(group)"
            [ariaLabel]="groupLabel(group)"
            value=""
            [options]="groupOptions(group)"
            [placement]="selectPlacement()"
            [triggerLabel]="groupLabel(group)"
            [triggerIcon]="vertical() ? groupIcons[group.id] : null"
            [triggerActive]="isGroupActive(group)"
            (valueChange)="applyFormat($event)"
          />
        } @else {
          @for (item of group.items; track item) {
            @if (item === 'heading') {
              <app-select
                class="heading-select"
                [title]="i18n.t('editor.formatBar.style')"
                [value]="currentHeading()"
                [options]="headingOptions()"
                [placement]="selectPlacement()"
                [triggerLabel]="vertical() || condensed() ? headingShortLabels[currentHeading()] : null"
                (valueChange)="applyHeading($event)"
              />
            } @else {
              @let action = actions[item];
              <button
                type="button"
                class="tool"
                [class.active]="bar.activeFormats().has(action.id)"
                [attr.aria-pressed]="bar.activeFormats().has(action.id)"
                [attr.aria-label]="i18n.t(action.labelKey)"
                [title]="tooltip(action)"
                [disabled]="!bar.canEdit()"
                tabindex="-1"
                (click)="apply(action)"
              >
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" [innerHTML]="icons[action.id]"></svg>
              </button>
            }
          }
        }
      </div>
    }
  `,
  styleUrls: ['./formatting-bar.component.scss'],
})
export class FormattingBarComponent {
  protected readonly bar = inject(FormattingBarService);
  protected readonly i18n = inject(I18nService);
  private readonly settingsService = inject(SettingsService);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly injector = inject(Injector);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly compact = inject(ViewportService).compact;
  private readonly sanitizer = inject(DomSanitizer);

  /** The icons are the app's own constant SVG markup (no user input), which Angular's sanitizer would strip. */
  protected readonly icons = Object.fromEntries(
    Object.values(FORMAT_ACTIONS).map(action => [action.id, this.sanitizer.bypassSecurityTrustHtml(action.icon)]),
  ) as Record<FormatId, SafeHtml>;

  protected readonly groupIcons = Object.fromEntries(
    Object.entries(GROUP_ICONS).map(([id, icon]) => [id, this.sanitizer.bypassSecurityTrustHtml(icon)]),
  ) as Record<CondensedGroupId, SafeHtml>;

  /** Length of the full bar along its axis (width, or height when vertical), `null` until measured. */
  private readonly fullLength = signal<number | null>(null);
  /** Room the page gives the bar along that axis. */
  private readonly available = signal(Number.POSITIVE_INFINITY);

  /** The full bar does not fit: one drop-down per group, to keep it short. */
  protected readonly condensed = computed(() => !this.compact() && shouldCondense(this.fullLength(), this.available()));

  protected readonly actions = FORMAT_ACTIONS;
  protected readonly tableTools = TABLE_TOOLS;
  /** The caret entered or left a link or a table: its actions are at the start of the bar. */
  private readonly context = computed(() => `${this.bar.link() !== null}${this.bar.table() !== null}`);
  /** On a phone the bar scrolls: the lists, the most used, come first. */
  protected readonly groups = computed(() =>
    this.compact() ? [...FORMATTING_BAR_GROUPS].sort((a, b) => Number(b.id === 'lists') - Number(a.id === 'lists')) : FORMATTING_BAR_GROUPS);
  protected readonly headingShortLabels = HEADING_SHORT_LABELS;
  protected readonly headingOptions = computed<SelectOption[]>(() => HEADING_FORMATS.map(id => ({ value: id, label: this.i18n.t(FORMAT_ACTIONS[id].labelKey) })));

  protected readonly vertical = computed(() => this.bar.position() === 'left' || this.bar.position() === 'right');

  /** The list opens towards the page: away from the edge the bar sits on. */
  protected readonly selectPlacement = computed<SelectPlacement>(() => {
    switch (this.bar.position()) {
      case 'left': return 'right';
      case 'right': return 'left';
      default: return 'below';
    }
  });

  protected readonly currentHeading = computed<HeadingFormat>(() => {
    const active = this.bar.activeFormats();
    return HEADING_FORMATS.find(id => id !== 'paragraph' && active.has(id)) ?? 'paragraph';
  });

  constructor() {
    afterNextRender(() => this.observeRoom());

    effect(() => {
      this.context();
      if (this.compact()) {
        this.host.nativeElement.scrollTo({ left: 0 });
      }
    });

    // Another size, side or language changes the length of the full bar: shown full again to be measured
    effect(() => {
      this.bar.mode();
      this.bar.position();
      this.i18n.language();
      this.fullLength.set(null);
      afterNextRender(() => this.measure(), { injector: this.injector });
    });
  }

  /** Measures again whenever the page (sidebar, window, panels) or the bar itself is resized. */
  private observeRoom(): void {
    const observer = new ResizeObserver(() => this.measure());
    const page = this.host.nativeElement.parentElement;

    observer.observe(this.host.nativeElement);
    if (page) {
      observer.observe(page);
    }
    this.destroyRef.onDestroy(() => observer.disconnect());
  }

  /** Room along the axis of the bar (the page's content box, minus the bar's own margins) and, while full, its length. */
  private measure(): void {
    const bar = this.host.nativeElement;
    const page = bar.parentElement;
    if (!page) {
      return;
    }

    const vertical = this.vertical();
    const own = getComputedStyle(bar);
    const box = getComputedStyle(page);
    const px = (value: string): number => Number.parseFloat(value) || 0;
    const room = vertical
      ? page.clientHeight - px(box.paddingTop) - px(box.paddingBottom) - px(own.marginTop) - px(own.marginBottom)
      : page.clientWidth - px(box.paddingLeft) - px(box.paddingRight) - px(own.marginLeft) - px(own.marginRight);

    this.available.set(room);
    if (!this.condensed()) {
      this.fullLength.set(contentLength(bar, own, vertical));
    }
  }

  protected tooltip(item: FormatAction): string {
    const shortcutId = SHORTCUT_IDS[item.id];
    const label = this.i18n.t(item.labelKey);
    return shortcutId ? `${label} (${this.settingsService.shortcutLabel(shortcutId)})` : label;
  }

  protected groupLabel(group: FormattingBarGroup): string {
    return group.id === 'heading' ? this.i18n.t('editor.formatBar.style') : this.i18n.t(GROUP_LABEL_KEYS[group.id]);
  }

  /** The toggles of a condensed group; the ones in effect under the caret are checked. */
  protected groupOptions(group: FormattingBarGroup): SelectOption[] {
    const active = this.bar.activeFormats();
    return group.items.filter(isFormat).map(id => ({
      value: id,
      label: this.i18n.t(FORMAT_ACTIONS[id].labelKey),
      icon: this.icons[id],
      active: active.has(id),
    }));
  }

  protected isGroupActive(group: FormattingBarGroup): boolean {
    const active = this.bar.activeFormats();
    return group.items.some(item => isFormat(item) && active.has(item));
  }

  protected applyFormat(value: string): void {
    const action = Object.values(FORMAT_ACTIONS).find(candidate => candidate.id === value);

    if (action) {
      this.apply(action);
    }
  }

  protected nextCell(): void {
    this.bar.run(view => moveToCell(view, 1));
  }

  protected applyTable(action: TableAction): void {
    this.bar.run(view => applyTableAction(view, action));
  }

  protected undo(): void {
    this.bar.run(view => undo(view));
  }

  protected redo(): void {
    this.bar.run(view => redo(view));
  }

  protected apply(item: FormatAction): void {
    this.bar.run(view => item.toggle(view));
  }

  protected applyHeading(value: string): void {
    const heading = HEADING_FORMATS.find(id => id === value);

    if (heading) {
      this.apply(FORMAT_ACTIONS[heading]);
    }
  }
}
