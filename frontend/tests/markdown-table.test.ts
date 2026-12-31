import { describe, it, expect } from 'vitest';
import { EditorState, TransactionSpec } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import {
  alignColumn, cellAt, createEmptyTable, insertColumn, insertRow, moveColumn, moveRow, parseTable, removeColumn, removeRow,
  serializeTable, tsvToMarkdownTable,
} from '../src/app/shared/codemirror/markdown-table';
import {
  TableAction, applyTableAction, describeTableAtCursor, formatTableAtCursor, insertInTable, moveToCell,
} from '../src/app/shared/codemirror/table-extension';
import { insertButtonPlacements } from '../src/app/shared/codemirror/table-insert-buttons';
import { tableMenu } from '../src/app/core/utils/table-menu.util';

const SAMPLE = [
  '| Colonne 1 | Colonne 2 | Colonne 3 |',
  '|-----------|:---------:|----------:|',
  '| Gauche    |  Centre   |    Droite |',
  '| Cellule   |  Cellule  |   Cellule |',
].join('\n');

/** Minimal stand-in for EditorView (no DOM in the test environment): only state, dispatch and focus are used. */
function createView(doc: string, anchor: number): EditorView {
  const view = {
    state: EditorState.create({ doc, selection: { anchor }, extensions: [markdown({ base: markdownLanguage })] }),
    focus: () => undefined,
  };

  return Object.assign(view, {
    dispatch: (spec: TransactionSpec) => {
      view.state = view.state.update(spec).state;
    },
  }) as unknown as EditorView;
}

describe('table parsing', () => {
  it('reads header, alignments and rows', () => {
    const { model } = parseTable(SAMPLE)!;

    expect(model.header).toEqual(['Colonne 1', 'Colonne 2', 'Colonne 3']);
    expect(model.align).toEqual(['none', 'center', 'right']);
    expect(model.rows).toEqual([['Gauche', 'Centre', 'Droite'], ['Cellule', 'Cellule', 'Cellule']]);
  });

  it('rejects text without a matching delimiter row', () => {
    expect(parseTable('| a | b |\n| c | d |')).toBeNull();
    expect(parseTable('| a | b |\n|---|')).toBeNull();
    expect(parseTable('| a | b |')).toBeNull();
  });

  it('pads short rows, drops extra cells and keeps escaped pipes', () => {
    const { model } = parseTable('a | b\n--|--\n1\n2 | 3 | 4\n x \\| y | z')!;

    expect(model.rows).toEqual([['1', ''], ['2', '3'], ['x \\| y', 'z']]);
  });

  it('locates the cell under an offset', () => {
    const parsed = parseTable(SAMPLE)!;

    expect(cellAt(parsed, 2)).toEqual({ row: 0, col: 0 });
    expect(cellAt(parsed, SAMPLE.indexOf('Centre'))).toEqual({ row: 1, col: 1 });
    expect(cellAt(parsed, SAMPLE.lastIndexOf('Cellule'))).toEqual({ row: 2, col: 2 });
    expect(cellAt(parsed, SAMPLE.indexOf(':---'))).toEqual({ row: 0, col: 1 });
  });
});

describe('table formatting', () => {
  it('is idempotent on an aligned table', () => {
    expect(serializeTable(parseTable(SAMPLE)!.model).text).toBe(SAMPLE);
  });

  it('aligns ragged pipes and honours column alignment', () => {
    const ragged = '|a|b|\n|:-|-:|\n|longer cell|x|';
    const formatted = serializeTable(parseTable(ragged)!.model).text;

    expect(formatted).toBe([
      '| a           |   b |',
      '|:------------|----:|',
      '| longer cell |   x |',
    ].join('\n'));
  });

  it('reports cell offsets in the serialized text', () => {
    const { text, cells } = serializeTable(parseTable(SAMPLE)!.model);

    expect(text.slice(cells[1]![1]!.from, cells[1]![1]!.to)).toBe('Centre');
    expect(text.slice(cells[0]![2]!.from, cells[0]![2]!.to)).toBe('Colonne 3');
  });

  it('creates an empty 2×2 table', () => {
    expect(createEmptyTable().text).toBe('|     |     |\n|-----|-----|\n|     |     |');
  });
});

describe('table edition', () => {
  const model = parseTable(SAMPLE)!.model;

  it('inserts and removes rows', () => {
    expect(insertRow(model, 1).rows).toEqual([model.rows[0], ['', '', ''], model.rows[1]]);
    expect(removeRow(model, 0).rows).toEqual([model.rows[1]]);
  });

  it('inserts and removes columns, alignment included', () => {
    const added = insertColumn(model, 1);

    expect(added.header).toEqual(['Colonne 1', '', 'Colonne 2', 'Colonne 3']);
    expect(added.align).toEqual(['none', 'none', 'center', 'right']);

    const removed = removeColumn(model, 1);

    expect(removed.header).toEqual(['Colonne 1', 'Colonne 3']);
    expect(removed.align).toEqual(['none', 'right']);
    expect(removed.rows[0]).toEqual(['Gauche', 'Droite']);
  });

  it('moves a row', () => {
    expect(moveRow(model, 1, 0).rows).toEqual([model.rows[1], model.rows[0]]);
    expect(moveRow(model, 0, 1).rows).toEqual([model.rows[1], model.rows[0]]);
  });

  it('moves a column with its alignment', () => {
    const moved = moveColumn(model, 2, 1);

    expect(moved.header).toEqual(['Colonne 1', 'Colonne 3', 'Colonne 2']);
    expect(moved.align).toEqual(['none', 'right', 'center']);
    expect(moved.rows[0]).toEqual(['Gauche', 'Droite', 'Centre']);
  });

  it('aligns a single column', () => {
    expect(alignColumn(model, 0, 'left').align).toEqual(['left', 'center', 'right']);
  });
});

describe('table actions on the editor', () => {
  it('describes the cursor cell and formats the table in place', () => {
    const doc = '| a | b |\n|---|---|\n| c | d |';
    const view = createView(doc, doc.length - 3);

    expect(describeTableAtCursor(view.state)).toEqual({ row: 1, col: 1, rowCount: 2, columnCount: 2 });
    formatTableAtCursor(view);
    expect(view.state.doc.toString()).toBe('| a   | b   |\n|-----|-----|\n| c   | d   |');
    // The caret stays in the same cell, at the same place
    expect(view.state.selection.main.head).toBe(view.state.doc.toString().indexOf('d'));
  });

  it('Tab / Shift-Tab move between cells and Tab on the last cell appends a row', () => {
    const doc = '| a | b |\n|---|---|\n| c | d |';
    const view = createView(doc, 2);
    const selected = (): string => view.state.sliceDoc(view.state.selection.main.from, view.state.selection.main.to);

    moveToCell(view, 1);
    expect(selected()).toBe('b');
    moveToCell(view, 1);
    expect(selected()).toBe('c');
    moveToCell(view, -1);
    expect(selected()).toBe('b');
    moveToCell(view, 1);
    moveToCell(view, 1);
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 1, col: 1 });
    moveToCell(view, 1);
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 2, col: 0, rowCount: 3 });
    expect(view.state.doc.toString().split('\n')).toHaveLength(4);
  });

  it('adds and deletes rows and columns from the cursor cell', () => {
    const doc = '| a | b |\n|---|---|\n| c | d |';
    const view = createView(doc, 2);

    applyTableAction(view, 'addRow');
    expect(view.state.doc.toString()).toBe('| a   | b   |\n|-----|-----|\n|     |     |\n| c   | d   |');
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 1, col: 0 });

    applyTableAction(view, 'deleteRow');
    applyTableAction(view, 'addColumn');
    expect(view.state.doc.toString().split('\n')[0]).toBe('| a   |     | b   |');

    applyTableAction(view, 'alignCenter');
    expect(view.state.doc.toString().split('\n')[1]).toBe('|-----|:---:|-----|');
  });

  it('refuses to delete the header row', () => {
    const view = createView('| a | b |\n|---|---|\n| c | d |', 2);

    expect(applyTableAction(view, 'deleteRow')).toBe(false);
  });

  it('moves the row and the column of the caret, which follows them', () => {
    const doc = '| a   | b   |\n|-----|----:|\n| c   |   d |\n| e   |   f |';
    const view = createView(doc, doc.indexOf('d'));

    expect(applyTableAction(view, 'moveRowDown')).toBe(true);
    expect(view.state.doc.toString()).toBe('| a   |   b |\n|-----|----:|\n| e   |   f |\n| c   |   d |');
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 2, col: 1 });

    expect(applyTableAction(view, 'moveColumnLeft')).toBe(true);
    expect(view.state.doc.toString()).toBe('|   b | a   |\n|----:|-----|\n|   f | e   |\n|   d | c   |');
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 2, col: 0 });
  });

  it.each<[string, TableAction[]]>([
    ['a', ['moveRowUp', 'moveRowDown', 'moveColumnLeft']],
    ['d', ['moveRowUp', 'moveColumnRight']],
    ['f', ['moveRowDown', 'moveColumnRight']],
  ])('refuses the moves out of the body, from cell %s, and disables them in the menu', (cell, refused) => {
    const doc = '| a | b |\n|---|---|\n| c | d |\n| e | f |';
    const view = createView(doc, doc.indexOf(cell));
    const info = describeTableAtCursor(view.state)!;
    const disabled = tableMenu(key => key, info).flatMap(group => group.children ?? []).filter(item => item.disabled).map(item => item.id);

    for (const action of refused) {
      expect(applyTableAction(view, action)).toBe(false);
      expect(disabled).toContain(`table:${action}`);
    }

    expect(disabled.filter(id => id.startsWith('table:move'))).toHaveLength(refused.length);
    expect(view.state.doc.toString()).toBe(doc);
  });

  it('inserts between the rows and columns of a rendered table without moving the caret into it', () => {
    const view = createView('text\n\n| a | b |\n|---|---|\n| c | d |\n\nend', 1);

    expect(insertInTable(view, 6, 'row', 0)).toBe(true);
    expect(insertInTable(view, 6, 'column', 1)).toBe(true);
    expect(view.state.doc.toString()).toBe([
      'text', '', '| a   |     | b   |', '|-----|-----|-----|', '|     |     |     |', '| c   |     | d   |', '', 'end',
    ].join('\n'));
    expect(view.state.selection.main.head).toBe(1);
  });

  it('appends to the table being edited and puts the caret in the new cell', () => {
    const view = createView('| a | b |\n|---|---|\n| c | d |', 2);

    insertInTable(view, 0, 'row', 1);
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 2, col: 0, rowCount: 3 });
    insertInTable(view, 0, 'column', 2);
    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 0, col: 2, columnCount: 3 });
  });

  it('recognises the empty table inserted by /table', () => {
    const view = createView(`intro

${createEmptyTable().text}`, 8);

    expect(describeTableAtCursor(view.state)).toMatchObject({ row: 0, col: 0, rowCount: 2, columnCount: 2 });
  });

  it('ignores a cursor outside of any table', () => {
    const view = createView('text\n\n| a | b |\n|---|---|\n| c | d |', 1);

    expect(describeTableAtCursor(view.state)).toBeNull();
    expect(formatTableAtCursor(view)).toBe(false);
  });
});

describe('spreadsheet paste', () => {
  it('converts a rectangular TSV block', () => {
    expect(tsvToMarkdownTable('Nom\tÂge\nAda\t36\nLinus\t54\n')).toBe([
      '| Nom   | Âge |',
      '|-------|-----|',
      '| Ada   | 36  |',
      '| Linus | 54  |',
    ].join('\n'));
  });

  it('escapes pipes and converts quoted multi-line cells', () => {
    const table = tsvToMarkdownTable('a\tb\r\n"x\ny"\tp|q\r\n')!;

    expect(parseTable(table)!.model.rows).toEqual([['x<br>y', 'p\\|q']]);
  });

  it('leaves ordinary text and ragged data alone', () => {
    expect(tsvToMarkdownTable('no tab here')).toBeNull();
    expect(tsvToMarkdownTable('one\ttwo')).toBeNull();
    expect(tsvToMarkdownTable('a\tb\nc')).toBeNull();
  });
});

describe('insert buttons', () => {
  const visible = { left: 100, right: 500, top: 0, bottom: 300 };
  const cell = { row: 2, col: 1, left: { x: 150, y: 60 }, right: { x: 250, y: 60 }, top: 50, bottom: 70, visible };

  it('puts one on each edge of the cell', () => {
    expect(insertButtonPlacements(cell)).toEqual([
      { axis: 'column', index: 1, x: 150, y: 60 },
      { axis: 'column', index: 2, x: 250, y: 60 },
      { axis: 'row', index: 2, x: 200, y: 70 },
      { axis: 'row', index: 1, x: 200, y: 50 },
    ]);
  });

  it('has none above the header', () => {
    expect(insertButtonPlacements({ ...cell, row: 0 }).filter(({ axis }) => axis === 'row')).toEqual([
      { axis: 'row', index: 0, x: 200, y: 70 },
    ]);
  });

  it('centers on the visible part of a cell wider than the editor and drops the edges out of view', () => {
    const wide = { ...cell, left: { x: -400, y: 60 }, right: { x: 2000, y: 60 } };

    expect(insertButtonPlacements(wide)).toEqual([
      { axis: 'row', index: 2, x: 300, y: 70 },
      { axis: 'row', index: 1, x: 300, y: 50 },
    ]);
  });
});
