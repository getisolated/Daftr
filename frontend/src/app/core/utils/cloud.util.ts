import { Language } from '../i18n/language.model';
import { translate, translatePlural } from '../i18n/translate';
import { TranslationKey } from '../i18n/translations';
import { CloudIndicator, CloudStatus } from '../models/cloud.model';
import { Folder, SidebarDragItem, TreeNote } from '../models/folder.model';

/**
 * Causes of a failure: the stable keys of the engine (`adapter_cloud::Error::reason`), then the refusals of the input
 * checks (`desktop::commands::cloud`).
 */
const ERROR_KEYS: Readonly<Record<string, TranslationKey>> = {
  unreachable: 'cloud.error.unreachable',
  tls: 'cloud.error.tls',
  unauthorized: 'cloud.error.unauthorized',
  forbidden: 'cloud.error.forbidden',
  not_found: 'cloud.error.notFound',
  rate_limited: 'cloud.error.rateLimited',
  quota_exceeded: 'cloud.error.quotaExceeded',
  server_failed: 'cloud.error.serverFailed',
  refused: 'cloud.error.refused',
  incompatible_server: 'cloud.error.incompatibleServer',
  wrong_recovery_key: 'cloud.error.wrongRecoveryKey',
  unknown_recovery_key: 'cloud.error.unknownRecoveryKey',
  storage_failed: 'cloud.error.storageFailed',
  not_joined: 'cloud.error.notJoined',
  already_joined: 'cloud.error.alreadyJoined',
  missing_secret: 'cloud.error.missingSecret',
  newer_link: 'cloud.error.newerLink',
  invalid_link: 'cloud.error.invalidLink',
  link_refused: 'cloud.error.linkRefused',
  link_contested: 'cloud.error.linkContested',
  link_expired: 'cloud.error.linkExpired',
  device_gone: 'cloud.error.deviceGone',
  'invalid server address': 'cloud.error.invalidAddress',
  'invalid access token': 'cloud.error.invalidToken',
  'invalid recovery key': 'cloud.error.invalidRecoveryKey',
  'Wrong password': 'profiles.error.wrongPassword',
};

/** Sentence for the cause of a failure; an unknown cause keeps its text after a generic sentence. */
export function cloudReason(reason: string, language: Language): string {
  const key = ERROR_KEYS[reason.trim()];

  return key ? translate(language, key) : translate(language, 'cloud.error.generic', { message: reason });
}

/** Message of a failed cloud command. */
export function cloudErrorMessage(error: unknown, language: Language): string {
  return cloudReason(error instanceof Error ? error.message : String(error), language);
}

/** What a state that is fine otherwise still has to say: notes left behind, or a Daftr too old to read some. */
function reservation(status: CloudStatus, language: Language): string | null {
  if (status.tooLarge > 0) {
    return translatePlural(language, 'cloud.status.tooLarge', status.tooLarge);
  }

  return status.unreadable ? translate(language, 'cloud.status.unreadable') : null;
}

/** How a state is shown; `null` without cloud. */
export function cloudIndicator(status: CloudStatus | null, language: Language): CloudIndicator | null {
  if (!status) {
    return null;
  }

  const reason = status.reason ? cloudReason(status.reason, language) : null;

  switch (status.state) {
    case 'syncing':
      return { tone: 'busy', label: translate(language, 'cloud.status.syncing'), detail: null };
    case 'paused':
      return { tone: 'off', label: translate(language, 'cloud.status.paused'), detail: null };
    case 'offline':
      return { tone: 'warning', label: translate(language, 'cloud.status.offline'), detail: reason };
    case 'quotaFull':
      return { tone: 'error', label: translate(language, 'cloud.status.quotaFull'), detail: translate(language, 'cloud.error.quotaExceeded') };
    case 'error':
      return { tone: 'error', label: translate(language, 'cloud.status.error'), detail: reason };
    case 'upToDate': {
      const detail = reservation(status, language);
      return { tone: detail ? 'warning' : 'ok', label: translate(language, 'cloud.status.upToDate'), detail };
    }
  }
}

/** The recovery key on two lines of seven groups, easier to copy by hand. */
export function recoveryKeyLines(key: string): string[] {
  const groups = key.split('-');
  const half = Math.ceil(groups.length / 2);

  return [groups.slice(0, half), groups.slice(half)].filter(line => line.length > 0).map(line => line.join('-'));
}

/** Whether what is placed in this folder (`null` = root) belongs to the cloud. */
export function isCloudFolder(folders: readonly Folder[], folderId: number | null): boolean {
  return folderId !== null && folders.some(folder => folder.id === folderId && folder.isCloud);
}

/** Among `items`, those that a move into `target` takes in or out of the cloud. */
export function cloudCrossings(
  items: readonly SidebarDragItem[],
  target: number | null,
  folders: readonly Folder[],
  notes: readonly TreeNote[],
): SidebarDragItem[] {
  const toCloud = isCloudFolder(folders, target);

  return items.filter(item => {
    const folderId = item.kind === 'folder' ? item.id : notes.find(note => note.id === item.id)?.folderId ?? null;
    return isCloudFolder(folders, folderId) !== toCloud;
  });
}
