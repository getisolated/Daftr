export interface Folder {
  id: number;
  /** Stable id, the same on every device. */
  uuid: string;
  name: string;
  /** `null` for a folder at the root of the tree. */
  parentId: number | null;
  createdAt: string;
  /** The default folder always exists: it can be neither deleted nor moved, and receives the notes created on the fly. */
  isDefault: boolean;
  /** Synced through the cloud: the Cloud folder and everything below it. */
  isCloud: boolean;
  /** The Cloud folder itself: it can be neither renamed, moved nor deleted. */
  isCloudRoot: boolean;
  /** Manual position among the siblings; `null` until the user reorders (then alphabetical, after the ordered ones). */
  sortOrder: number | null;
  /** `#rrggbb` chosen in the sidebar, `null` for none. */
  color: string | null;
}

/** What the sidebar needs to know about a note to place it in the tree. */
export interface TreeNote {
  id: number;
  title: string;
  folderId: number | null;
  sortOrder: number | null;
  color?: string | null;
}

export interface FolderTreeNode {
  folder: Folder;
  /** 0 for a root folder. */
  depth: number;
  children: FolderTreeNode[];
  /** Notes directly inside this folder. */
  notes: TreeNote[];
  /** Notes inside this folder and all its sub-folders. */
  noteCount: number;
}

export type FolderTreeRow =
  | { kind: 'folder'; depth: number; node: FolderTreeNode }
  | { kind: 'note'; depth: number; note: TreeNote };

/** What is being dragged in the sidebar. */
export interface SidebarDragItem {
  kind: 'note' | 'folder';
  id: number;
}

/** Where a dragged item lands: inside a folder (`null` = root), or at an exact position among siblings. */
export type DropPlacement =
  | { kind: 'into'; folderId: number | null }
  | { kind: 'between'; parentId: number | null; anchorId: number; side: 'before' | 'after' };

/** Confirmation the sidebar is waiting for. */
export type SidebarDialogState =
  | { kind: 'deleteFolder'; folderId: number }
  | { kind: 'deepFolder'; parentId: number }
  | { kind: 'emptyFolder'; folderId: number }
  /** `run` takes notes out of the cloud: they disappear from the other devices. */
  | { kind: 'leaveCloud'; transfer: boolean; run: () => Promise<void> }
  /** Several selected items at once (already reduced to the top-level ones). */
  | { kind: 'bulkDelete'; items: SidebarDragItem[] };

/** One destination of the "Move to…" dialog. */
export interface FolderOption {
  /** `null` for the root of the tree. */
  id: number | null;
  label: string;
  depth: number;
  /** A folder cannot go into itself or one of its own sub-folders. */
  disabled: boolean;
}

/** What happens to the content of a deleted folder (its sub-folders are always deleted). */
export type FolderDeleteMode = 'moveToRoot' | 'deleteAll';

/** Beyond this depth the tree gets hard to navigate: the user is warned, not blocked. */
export const FOLDER_RECOMMENDED_MAX_DEPTH = 4;

export const DEFAULT_FOLDER_NAME = 'Inbox';

/** Name of the sample notes folder in English; the folder is recognised by its name, whichever language created it. */
export const GETTING_STARTED_FOLDER_NAME = 'Getting started';

/** Every name the sample notes folder may have been created with (one per language). */
export const GETTING_STARTED_FOLDER_NAMES: readonly string[] = [GETTING_STARTED_FOLDER_NAME, 'Premiers pas'];
