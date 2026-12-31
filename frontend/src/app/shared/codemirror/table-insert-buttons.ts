import { EditorView, PluginValue, ViewPlugin, ViewUpdate } from '@codemirror/view';
import { cellAt, parseTable } from './markdown-table';
import { TableAxis, canInsertInTables, insertInTable, tableAtPos } from './table-extension';
import { translatorOf } from './translator';

/** Half the size of a button: how far it sticks out of the edge it is centered on. */
const BUTTON_RADIUS = 8;

interface Point {
  x: number;
  y: number;
}

interface Box {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** Edges of the hovered cell, in client coordinates. */
interface HoveredCell {
  /** A position in its table. */
  pos: number;
  /** 0 = header. */
  row: number;
  col: number;
  /** Its left and right edges can be on different lines: wrapped markdown. */
  left: Point;
  right: Point;
  top: number;
  bottom: number;
  /** Part of the editor where the cell can be seen. */
  visible: Box;
}

interface Placement extends Point {
  axis: TableAxis;
  index: number;
}

interface Measure {
  pos: number;
  origin: Point;
  placements: Placement[];
}

const clamp = (value: number, min: number, max: number): number => Math.max(min, Math.min(value, max));

/** Middle of the visible part of `from`–`to`. */
const visibleMiddle = (from: number, to: number, min: number, max: number): number =>
  (clamp(from, min, max) + clamp(to, min, max)) / 2;

/** One button per edge of the cell, centered on what is visible of that edge; none on an edge scrolled out of view. */
export function insertButtonPlacements({ row, col, left, right, top, bottom, visible }: Omit<HoveredCell, 'pos'>): Placement[] {
  const middle = left.y === right.y
    ? visibleMiddle(left.x, right.x, visible.left, visible.right)
    : (visible.left + visible.right) / 2;
  const placements: Placement[] = [
    { axis: 'column', index: col, ...left },
    { axis: 'column', index: col + 1, ...right },
    { axis: 'row', index: row, x: middle, y: bottom },
  ];

  // Nothing goes above the header
  if (row > 0) {
    placements.push({ axis: 'row', index: row - 1, x: middle, y: top });
  }

  return placements.filter(({ x, y }) => x >= visible.left && x <= visible.right && y >= visible.top && y <= visible.bottom);
}

/** Small "+" buttons on the edges of the table cell under the mouse, each inserting a row or a column right there. */
class TableInsertButtons implements PluginValue {
  private readonly layer = document.createElement('div');
  private pointer: Point | null = null;

  constructor(private readonly view: EditorView) {
    this.layer.className = 'cm-md-table-insert-layer';
    view.dom.appendChild(this.layer);
    view.dom.addEventListener('pointermove', this.onPointerMove);
    view.dom.addEventListener('pointerleave', this.onPointerLeave);
    // Capture: the scroll of a wide table does not bubble
    view.dom.addEventListener('scroll', this.onScroll, true);
  }

  update(update: ViewUpdate): void {
    // Typing or moving the caret puts them away until the mouse moves again
    if (update.docChanged || update.selectionSet) {
      this.pointer = null;
      this.layer.replaceChildren();
    } else if (update.geometryChanged) {
      this.refresh();
    }
  }

  destroy(): void {
    this.view.dom.removeEventListener('pointermove', this.onPointerMove);
    this.view.dom.removeEventListener('pointerleave', this.onPointerLeave);
    this.view.dom.removeEventListener('scroll', this.onScroll, true);
    this.layer.remove();
  }

  private readonly onPointerMove = (event: PointerEvent): void => {
    // A finger does not hover; a pressed button is a selection being made
    if (event.pointerType === 'touch' || event.buttons !== 0) {
      this.onPointerLeave();
    } else if (!this.layer.contains(event.target as Node)) {
      this.pointer = { x: event.clientX, y: event.clientY };
      this.refresh();
    }
  };

  private readonly onPointerLeave = (): void => {
    this.pointer = null;
    this.layer.replaceChildren();
  };

  private readonly onScroll = (): void => this.refresh();

  private refresh(): void {
    if (this.pointer) {
      this.view.requestMeasure({ key: this, read: () => this.measure(), write: measure => this.render(measure) });
    }
  }

  private measure(): Measure | null {
    const cell = this.pointer && canInsertInTables(this.view.state) ? this.cellUnder(this.pointer) : null;

    if (!cell) {
      return null;
    }

    const { left, top } = this.view.dom.getBoundingClientRect();

    return { pos: cell.pos, origin: { x: left, y: top }, placements: insertButtonPlacements(cell) };
  }

  private render(measure: Measure | null): void {
    this.layer.replaceChildren(...(measure?.placements ?? []).map(({ axis, index, x, y }) => {
      const button = document.createElement('button');
      const label = translatorOf(this.view.state)(axis === 'row' ? 'editor.table.insertRowHere' : 'editor.table.insertColumnHere');

      button.type = 'button';
      button.tabIndex = -1;
      button.className = 'cm-md-table-insert';
      button.dataset['axis'] = axis;
      button.dataset['index'] = String(index);
      button.title = label;
      button.setAttribute('aria-label', label);
      button.style.left = `${(x - measure!.origin.x) / this.view.scaleX - BUTTON_RADIUS}px`;
      button.style.top = `${(y - measure!.origin.y) / this.view.scaleY - BUTTON_RADIUS}px`;
      // Keeps the editor focus and its selection
      button.addEventListener('mousedown', event => event.preventDefault());
      button.addEventListener('click', (event) => {
        insertInTable(this.view, measure!.pos, axis, index);
        // The mouse is now over the new row (column): ready for another one
        this.pointer = { x: event.clientX, y: event.clientY };
        this.refresh();
      });

      return button;
    }));
  }

  private cellUnder(pointer: Point): HoveredCell | null {
    // The buttons can be between the mouse and the cell: after a click or a scroll
    const target = document.elementsFromPoint(pointer.x, pointer.y).find(element => !this.layer.contains(element));

    if (!target || !this.view.contentDOM.contains(target)) {
      return null;
    }

    const cell = target.closest<HTMLElement>('.cm-md-table th, .cm-md-table td');

    if (cell) {
      return this.renderedCell(cell);
    }

    return target.closest('.cm-md-table-line') ? this.markdownCell(pointer) : null;
  }

  private renderedCell(cell: HTMLElement): HoveredCell {
    const wrap = cell.closest<HTMLElement>('.cm-md-table-wrap')!;
    const { left, right, top, bottom } = cell.getBoundingClientRect();
    const bounds = wrap.getBoundingClientRect();
    const editor = this.visibleBox();
    const visible = { ...editor, left: Math.max(editor.left, bounds.left), right: Math.min(editor.right, bounds.right) };
    const y = visibleMiddle(top, bottom, visible.top, visible.bottom);

    return {
      pos: this.view.posAtDOM(wrap),
      row: Number(cell.dataset['row']),
      col: Number(cell.dataset['col']),
      left: { x: left, y },
      right: { x: right, y },
      top,
      bottom,
      visible,
    };
  }

  /** The edges of a cell shown as markdown are its pipes. */
  private markdownCell(pointer: Point): HoveredCell | null {
    const { view } = this;
    const pos = view.posAtCoords(pointer);
    const table = pos === null ? null : tableAtPos(view.state, pos);
    const parsed = table ? parseTable(table.text) : null;

    if (pos === null || !table || !parsed) {
      return null;
    }

    const { row, col } = cellAt(parsed, pos - table.from);
    const lineIndex = row === 0 ? 0 : row + 1;
    const span = parsed.lines[lineIndex]![col];

    if (!span) {
      return null;
    }

    const lineStart = table.from + parsed.lineStarts[lineIndex]!;
    const left = this.pipeAt(lineStart + Math.max(0, span.segFrom - 1));
    const right = this.pipeAt(lineStart + span.segTo);
    // The delimiter line goes with the header
    const lastLine = view.lineBlockAt(table.from + parsed.lineStarts[row === 0 ? 1 : lineIndex]!);

    return left && right && {
      pos: table.from,
      row,
      col,
      left,
      right,
      top: view.documentTop + view.lineBlockAt(lineStart).top * view.scaleY,
      bottom: view.documentTop + lastLine.bottom * view.scaleY,
      visible: this.visibleBox(),
    };
  }

  private pipeAt(pos: number): Point | null {
    const coords = this.view.coordsAtPos(pos, 1);

    return coords && { x: coords.left + this.view.defaultCharacterWidth * this.view.scaleX / 2, y: (coords.top + coords.bottom) / 2 };
  }

  /** The editor without its gutters, which stay in place when the text scrolls sideways. */
  private visibleBox(): Box {
    const { scrollDOM } = this.view;
    const { left, top } = scrollDOM.getBoundingClientRect();
    const gutters = scrollDOM.querySelector('.cm-gutters')?.getBoundingClientRect();

    return {
      left: Math.max(left, gutters?.right ?? left),
      right: left + scrollDOM.clientWidth * this.view.scaleX,
      top,
      bottom: top + scrollDOM.clientHeight * this.view.scaleY,
    };
  }
}

export const tableInsertButtons = [
  ViewPlugin.fromClass(TableInsertButtons),
  EditorView.baseTheme({
    '.cm-md-table-insert-layer': {
      position: 'absolute',
      inset: '0',
      overflow: 'hidden',
      pointerEvents: 'none',
      zIndex: '5',
    },
    '.cm-md-table-insert': {
      position: 'absolute',
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      boxSizing: 'border-box',
      width: `${BUTTON_RADIUS * 2}px`,
      height: `${BUTTON_RADIUS * 2}px`,
      padding: '0',
      border: '1px solid var(--daftr-border)',
      borderRadius: '50%',
      background: 'var(--daftr-bg)',
      color: 'var(--daftr-text-dimmed)',
      cursor: 'pointer',
      pointerEvents: 'auto',
    },
    // Drawn, not typed: a "+" character is not centered in its line
    '.cm-md-table-insert::before, .cm-md-table-insert::after': {
      content: '""',
      position: 'absolute',
      width: '8px',
      height: '1.5px',
      background: 'currentColor',
    },
    '.cm-md-table-insert::after': { transform: 'rotate(90deg)' },
    '.cm-md-table-insert:hover': {
      borderColor: 'var(--daftr-accent)',
      background: 'var(--daftr-accent)',
      color: 'var(--daftr-bg)',
    },
  }),
];
