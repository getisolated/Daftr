import { Injectable, OnDestroy, computed, inject, signal } from '@angular/core';
import { I18nService } from '../i18n/i18n.service';
import { CloudAdopted, CloudDevice, CloudDialog, CloudJoin, CloudLink, CloudOverview } from '../models/cloud.model';
import { cloudErrorMessage, cloudIndicator, cloudReason } from '../utils/cloud.util';
import { CloudBridgeService } from './cloud-bridge.service';
import { NotesService } from './notes.service';
import { TabsService } from './tabs.service';
import { ToastService } from './toast.service';

/** Category of the cloud in the settings editor (see SETTING_DEFINITIONS). */
export const CLOUD_SETTINGS_CATEGORY = 'cloud.settings.category';

/**
 * State of the cloud sync of the active profile: server and status, devices of the local network waiting for an answer,
 * linking of a device from both sides. The engine runs in the main process; this service only follows its events and
 * calls its commands.
 */
@Injectable({ providedIn: 'root' })
export class CloudService implements OnDestroy {
  private readonly bridge = inject(CloudBridgeService);
  private readonly i18n = inject(I18nService);
  private readonly notes = inject(NotesService);
  private readonly tabs = inject(TabsService);
  private readonly toasts = inject(ToastService);

  private readonly _overview = signal<CloudOverview | null>(null);
  private readonly _link = signal<CloudLink | null>(null);
  private readonly _join = signal<CloudJoin | null>(null);
  private readonly _dialog = signal<CloudDialog | null>(null);
  /** Requests put off with "Later": they wait in the settings. */
  private readonly _postponed = signal<ReadonlySet<string>>(new Set());
  private readonly unsubscribers: (() => void)[];
  /** Number of the last read: an older answer that arrives after it is dropped. */
  private lastRead = 0;

  /** `null` until read, and outside the desktop app. */
  readonly overview = this._overview.asReadonly();
  readonly connected = computed(() => (this._overview()?.server ?? null) !== null);
  readonly passwordRequired = computed(() => this._overview()?.passwordRequired ?? false);
  readonly indicator = computed(() => cloudIndicator(this._overview()?.status ?? null, this.i18n.language()));
  /** First device of the local network waiting for access to this cloud, unless put off. */
  readonly request = computed(() => this._overview()?.requests.find(request => !this._postponed().has(request.deviceKey)) ?? null);
  /** Step of "Link a device"; `null` when closed. */
  readonly link = this._link.asReadonly();
  /** Step of "Join an existing cloud"; `null` when closed. */
  readonly join = this._join.asReadonly();
  readonly dialog = this._dialog.asReadonly();

  constructor() {
    this.unsubscribers = [
      this.bridge.onChanged(() => void this.refresh()),
      this.bridge.onLink(step => this.onLinkStep(step)),
      this.bridge.onJoin(step => this.onJoinStep(step)),
      this.bridge.onAdopted(event => this.onAdopted(event)),
      this.bridge.onNotesLeft(uuids => this.onNotesLeft(uuids)),
    ];
    void this.refresh();
  }

  ngOnDestroy(): void {
    this.unsubscribers.forEach(unsubscribe => unsubscribe());
  }

  errorMessage(error: unknown): string {
    return cloudErrorMessage(error, this.i18n.language());
  }

  async refresh(): Promise<void> {
    const read = ++this.lastRead;

    try {
      const overview = await this.bridge.overview();

      if (read === this.lastRead) {
        this._overview.set(overview);
      }
    } catch (error) {
      console.error('[Cloud] State not read:', error);
    }
  }

  openDialog(dialog: CloudDialog): void {
    this._dialog.set(dialog);
  }

  closeDialog(): void {
    this._dialog.set(null);
  }

  /** Connects the profile; a new cloud (no `recovery`) then shows its recovery key, to be saved. */
  async connect(server: string, token: string, recovery: string | null): Promise<void> {
    await this.bridge.connect(server, token, recovery);
    await this.refresh();

    if (recovery === null) {
      this.openDialog('newRecovery');
    }
  }

  async disconnect(erase: boolean): Promise<void> {
    await this.bridge.disconnect(erase);
    await this.refresh();
  }

  recoveryKey(password: string | null): Promise<string> {
    return this.bridge.recoveryKey(password);
  }

  devices(): Promise<CloudDevice[]> {
    return this.bridge.devices();
  }

  revokeDevice(id: string): Promise<void> {
    return this.bridge.revokeDevice(id);
  }

  syncNow(): Promise<void> {
    return this.bridge.syncNow();
  }

  async startLink(copy: boolean, password: string | null): Promise<void> {
    this._link.set({ step: 'opening' });

    try {
      await this.bridge.startLink(copy, password);
    } catch (error) {
      this._link.set(null);
      throw error;
    }
  }

  answerLink(accept: boolean): Promise<void> {
    return this.bridge.answerLink(accept);
  }

  async stopLink(): Promise<void> {
    this._link.set(null);
    await this.bridge.stopLink();
  }

  async startJoin(uri: string): Promise<void> {
    this._join.set({ step: 'opening' });

    try {
      await this.bridge.startJoin(uri);
    } catch (error) {
      this._join.set(null);
      throw error;
    }
  }

  async stopJoin(): Promise<void> {
    this._join.set(null);
    await this.bridge.stopJoin();
  }

  postponeRequest(deviceKey: string): void {
    this._postponed.update(keys => new Set([...keys, deviceKey]));
  }

  /** Asks again about a device put off. */
  resumeRequest(deviceKey: string): void {
    this._postponed.update(keys => new Set([...keys].filter(key => key !== deviceKey)));
  }

  async answerRequest(deviceKey: string, accept: boolean, password: string | null): Promise<void> {
    try {
      await this.bridge.answerRequest(deviceKey, accept, password);
    } finally {
      await this.refresh();
    }
  }

  /** A step that arrives once the dialog is closed must not bring it back. */
  private onLinkStep(step: CloudLink): void {
    if (this._link() !== null) {
      this._link.set(step);
    }
  }

  private onJoinStep(step: CloudJoin): void {
    if (step.step === 'joined') {
      this._join.set(null);
      this.toasts.show(this.i18n.t('cloud.toast.joined'));
      void this.refresh();
    } else if (this._join() !== null) {
      this._join.set(step);
    }
  }

  /** A device of the local network gave this one access to its cloud. */
  private onAdopted(event: CloudAdopted): void {
    const profile = event.profileName ?? this.i18n.t('profiles.defaultName');
    const message = event.reason === null
      ? this.i18n.t('cloud.toast.adopted', { profile, device: event.deviceName })
      : this.i18n.t('cloud.toast.adoptFailed', { profile, reason: cloudReason(event.reason, this.i18n.language()) });

    this.toasts.show(message);
  }

  /** The lists are about to be read again: the notes that left are still in them, so their tabs can be found. */
  private onNotesLeft(uuids: string[]): void {
    const left = new Set(uuids);
    const ids = this.notes.notes().filter(note => left.has(note.uuid)).map(note => note.id);

    this.tabs.dropNotes(new Set(ids));
    this.toasts.show(this.i18n.plural('cloud.toast.notesLeft', uuids.length));
  }
}
