import type { Translator } from '../i18n/translate';
import { TableAction, TableCursorInfo, canMoveInTable } from '../../shared/codemirror/table-extension';
import type { ContextMenuItem } from '../../shared/context-menu/context-menu.component';

export const TABLE_ACTION_PREFIX = 'table:';

const ACTION_ICONS: Record<TableAction, string> = {
  addColumn: 'M4 4h6v16H4zM17 9v6M14 12h6',
  addRow: 'M4 4h16v6H4zM12 14v6M9 17h6',
  deleteColumn: 'M4 4h6v16H4zM14.5 9.5l5 5M19.5 9.5l-5 5',
  deleteRow: 'M4 4h16v6H4zM9.5 14.5l5 5M14.5 14.5l-5 5',
  moveColumnLeft: 'M20 4v16M15 12H4M9 7l-5 5 5 5',
  moveColumnRight: 'M4 4v16M9 12h11M15 7l5 5-5 5',
  moveRowUp: 'M4 20h16M12 15V4M7 9l5-5 5 5',
  moveRowDown: 'M4 4h16M12 9v11M7 15l5 5 5-5',
  alignLeft: 'M4 6h16M4 12h10M4 18h13',
  alignCenter: 'M4 6h16M7 12h10M5.5 18h13',
  alignRight: 'M4 6h16M10 12h10M7 18h13',
};

const ICON_INSERT = 'M12 5v14M5 12h14';
const ICON_DELETE = 'M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2';
const ICON_MOVE = 'M12 3v18M3 12h18M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3';

/** Context-menu entries of a table cell: they act on its row and on its column, one submenu per kind of action. */
export function tableMenu(t: Translator, cell: TableCursorInfo): ContextMenuItem[] {
  const item = (action: TableAction, label: string, enabled = true): ContextMenuItem => ({
    id: `${TABLE_ACTION_PREFIX}${action}`, label, icon: ACTION_ICONS[action], disabled: !enabled,
  });

  return [
    { id: 'table-insert', label: t('editor.menu.table.insert'), icon: ICON_INSERT, children: [
      item('addColumn', t('editor.menu.table.insertColumnRight')),
      item('addRow', t('editor.menu.table.insertRowBelow')),
    ] },
    { id: 'table-delete', label: t('editor.menu.table.delete'), icon: ICON_DELETE, children: [
      item('deleteColumn', t('editor.menu.table.deleteColumn'), cell.columnCount > 1),
      item('deleteRow', t('editor.menu.table.deleteRow'), cell.row > 0),
    ] },
    { id: 'table-move', label: t('editor.menu.table.move'), icon: ICON_MOVE, children: [
      item('moveColumnLeft', t('editor.menu.table.moveColumnLeft'), canMoveInTable(cell, 'moveColumnLeft')),
      item('moveColumnRight', t('editor.menu.table.moveColumnRight'), canMoveInTable(cell, 'moveColumnRight')),
      item('moveRowUp', t('editor.menu.table.moveRowUp'), canMoveInTable(cell, 'moveRowUp')),
      item('moveRowDown', t('editor.menu.table.moveRowDown'), canMoveInTable(cell, 'moveRowDown')),
    ] },
    { id: 'table-align', label: t('editor.menu.table.align'), icon: ACTION_ICONS.alignLeft, children: [
      item('alignLeft', t('editor.menu.table.alignLeft')),
      item('alignCenter', t('editor.menu.table.alignCenter')),
      item('alignRight', t('editor.menu.table.alignRight')),
    ] },
  ];
}
