import { isMobileUserAgent } from './app/core/utils/mobile.util';
import { bootstrapApplication } from '@angular/platform-browser';
import { appConfig } from './app/app.config';
import { AppComponent } from './app/app.component';
import { OverlayComponent } from './app/features/overlay/overlay.component';
import { UnlockComponent } from './app/features/profiles/unlock.component';
import { loadCapabilities } from './app/core/services/capabilities.service';
import { currentWindowLabel } from './app/core/services/desktop-api';
import { setSessionProfile } from './app/core/services/profile-session';
import { fetchProfilesState } from './app/core/services/profiles-bridge.service';
import { ProfilesState } from './app/core/models/profile.model';
import { migrateStorageKeys } from './app/core/utils/storage-migration';

// Keys saved before the app became Daftr are renamed before any service reads them
try {
  migrateStorageKeys(localStorage);
} catch {
  // Storage unavailable: nothing to migrate
}

// The main process loads the same bundle in the quick-note window, labelled `overlay`
const isOverlay = currentWindowLabel() === 'overlay';
if (isOverlay) {
  document.documentElement.classList.add('overlay-mode');
}

// The native menu of the webview never shows; the app draws its own. Not in the capture phase: CodeMirror ignores an event
// already cancelled, and the menu of the editor would never open.
// On a phone, cancelling a long press on a text would also cancel its selection, with the system's copy and paste.
const SELECTABLE_TEXT = '.cm-content, app-markdown-preview, input, textarea';
const onTouchDevice = isMobileUserAgent(navigator.userAgent);
document.addEventListener('contextmenu', event => {
  if (!onTouchDevice || !(event.target instanceof Element && event.target.closest(SELECTABLE_TEXT))) {
    event.preventDefault();
  }
});

/** The active profile, read before any service: its session keys depend on it. `null` when it cannot be read. */
async function readProfiles(): Promise<ProfilesState | null> {
  try {
    return await fetchProfilesState();
  } catch (error) {
    console.error('[Daftr] Profiles not read:', error);
    return null;
  }
}

async function start(): Promise<void> {
  const [profiles] = await Promise.all([readProfiles(), loadCapabilities()]);
  setSessionProfile(profiles?.activeId ?? null);

  // A protected profile shows its lock screen: nothing of its data is read before its password
  if (isOverlay) {
    await bootstrapApplication(OverlayComponent, appConfig);
  } else if (profiles?.locked) {
    await bootstrapApplication(UnlockComponent, appConfig);
  } else {
    await bootstrapApplication(AppComponent, appConfig);
  }
}

start().catch((err) => console.error(err));
