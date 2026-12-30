import type { Translator } from '../i18n/translate';
import { TableAction, TableCursorInfo, canMoveInTable } from '../../shared/codemirror/table-extension';
import type { ContextMenuEntry, ContextMenuItem } from '../../shared/context-menu/context-menu.component';

export const TABLE_ACTION_PREFIX = 'table:';

/** Context-menu entries of a table cell: they act on its row and on its column. */
export function tableMenu(t: Translator, cell: TableCursorInfo): ContextMenuEntry[] {
  const item = (action: TableAction, label: string, enabled = true): ContextMenuItem => ({
    id: `${TABLE_ACTION_PREFIX}${action}`, label, disabled: !enabled,
  });

  return [
    item('addColumn', t('editor.menu.table.insertColumnRight')),
    item('addRow', t('editor.menu.table.insertRowBelow')),
    { divider: true },
    item('deleteColumn', t('editor.menu.table.deleteColumn'), cell.columnCount > 1),
    item('deleteRow', t('editor.menu.table.deleteRow'), cell.row > 0),
    { divider: true },
    item('moveColumnLeft', t('editor.menu.table.moveColumnLeft'), canMoveInTable(cell, 'moveColumnLeft')),
    item('moveColumnRight', t('editor.menu.table.moveColumnRight'), canMoveInTable(cell, 'moveColumnRight')),
    item('moveRowUp', t('editor.menu.table.moveRowUp'), canMoveInTable(cell, 'moveRowUp')),
    item('moveRowDown', t('editor.menu.table.moveRowDown'), canMoveInTable(cell, 'moveRowDown')),
    { divider: true },
    item('alignLeft', t('editor.menu.table.alignLeft')),
    item('alignCenter', t('editor.menu.table.alignCenter')),
    item('alignRight', t('editor.menu.table.alignRight')),
  ];
}
