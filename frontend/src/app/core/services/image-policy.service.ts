import { Injectable, computed, effect, inject, signal, untracked } from '@angular/core';
import { AppSettings } from '../models/settings.model';
import { imagePolicy, imageSources, isPolicyTooStrict } from '../utils/image-policy.util';
import { PendingSavesService } from './pending-saves.service';
import { SettingsService } from './settings.service';

/**
 * Enforces the "Internet images" setting with a `<meta>` Content-Security-Policy, so the web view itself refuses the
 * requests, wherever they come from (image, CSS background, diagram). It adds up with the policy of the window
 * (`tauri.conf.json`), which must keep `img-src` open: this one can only narrow it.
 */
@Injectable({ providedIn: 'root' })
export class ImagePolicyService {
  private readonly settingsService = inject(SettingsService);
  private readonly pendingSaves = inject(PendingSavesService);
  private readonly _applied = signal<readonly (readonly string[])[]>([]);

  /** Policies the page obeys, oldest first: a rendering that reads it is redone under the new one. */
  readonly applied = this._applied.asReadonly();
  /** The setting allows more than the page does: see `reload`. */
  readonly needsReload = computed(() => isPolicyTooStrict(this._applied(), imageSources(this.settingsService.settings())));

  constructor() {
    effect(() => {
      const settings = this.settingsService.settings();
      untracked(() => this.apply(settings));
    });
  }

  /** Resolves once the policy is in place: awaited before the first note is rendered. */
  async start(): Promise<void> {
    await this.settingsService.ready;
    this.apply(this.settingsService.settings());
  }

  /** The only way to loosen a policy. The pending edits are saved first. */
  async reload(): Promise<void> {
    await this.pendingSaves.flushAll();
    location.reload();
  }

  private apply(settings: AppSettings): void {
    const sources = imageSources(settings);
    const isKnown = this._applied().some(policy => sources !== null && imagePolicy(policy) === imagePolicy(sources));

    if (sources === null || isKnown) {
      return;
    }

    const meta = document.createElement('meta');
    meta.httpEquiv = 'Content-Security-Policy';
    meta.content = imagePolicy(sources);
    document.head.append(meta);
    this._applied.update(applied => [...applied, sources]);
  }
}
