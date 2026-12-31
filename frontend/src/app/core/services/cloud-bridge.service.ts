import { Injectable } from '@angular/core';
import { CloudAdopted, CloudDevice, CloudJoin, CloudLink, CloudOverview } from '../models/cloud.model';
import { call, inDesktop, subscribe } from './desktop-api';

const NOT_IN_DESKTOP = 'Not in the desktop app';

/**
 * Commands and events of the cloud sync of the active profile (Rust module `desktop::commands::cloud`). A failure
 * rejects with an `Error` whose message is a stable key, translated by `cloudErrorMessage`.
 */
@Injectable({ providedIn: 'root' })
export class CloudBridgeService {
  private readonly available = inDesktop();

  async overview(): Promise<CloudOverview | null> {
    return this.available ? call<CloudOverview>('cloud_state') : null;
  }

  /** Without `recovery`, creates a new cloud. */
  connect(server: string, token: string, recovery: string | null): Promise<void> {
    return this.required('cloud_connect', { server, token, recovery });
  }

  /** The notes stay here; `erase` also deletes them from the server, for every device. */
  disconnect(erase: boolean): Promise<void> {
    return this.required('cloud_disconnect', { erase });
  }

  recoveryKey(password: string | null): Promise<string> {
    return this.required('cloud_recovery_key', { password });
  }

  devices(): Promise<CloudDevice[]> {
    return this.required('cloud_devices');
  }

  revokeDevice(id: string): Promise<void> {
    return this.required('cloud_revoke_device', { id });
  }

  /** Shows a renewed QR code, or a single link to paste (`copy`); the steps arrive by `onLink`. */
  startLink(copy: boolean, password: string | null): Promise<void> {
    return this.required('cloud_start_link', { copy, password });
  }

  answerLink(accept: boolean): Promise<void> {
    return this.required('cloud_answer_link', { accept });
  }

  stopLink(): Promise<void> {
    return this.required('cloud_stop_link');
  }

  /** Asks for the cloud of another device with the link it shows; the steps arrive by `onJoin`. */
  startJoin(uri: string): Promise<void> {
    return this.required('cloud_start_join', { uri });
  }

  stopJoin(): Promise<void> {
    return this.required('cloud_stop_join');
  }

  answerRequest(deviceKey: string, accept: boolean, password: string | null): Promise<void> {
    return this.required('cloud_answer_request', { deviceKey, accept, password });
  }

  syncNow(): Promise<void> {
    return this.required('cloud_sync_now');
  }

  onChanged(callback: () => void): () => void {
    return subscribe('cloud:changed', callback);
  }

  onLink(callback: (step: CloudLink) => void): () => void {
    return subscribe('cloud:link', callback);
  }

  onJoin(callback: (step: CloudJoin) => void): () => void {
    return subscribe('cloud:join', callback);
  }

  onAdopted(callback: (event: CloudAdopted) => void): () => void {
    return subscribe('cloud:adopted', callback);
  }

  /** Uuids of the notes another device moved out of the cloud: they left this one. */
  onNotesLeft(callback: (uuids: string[]) => void): () => void {
    return subscribe('cloud:notes-left', callback);
  }

  private required<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    return this.available ? call<T>(command, args) : Promise.reject(new Error(NOT_IN_DESKTOP));
  }
}
