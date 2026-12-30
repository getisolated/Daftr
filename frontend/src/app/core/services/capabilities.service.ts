import { Injectable } from '@angular/core';
import type { AppCapabilitiesDto } from '../bindings/AppCapabilitiesDto';
import { isMobileUserAgent } from '../utils/mobile.util';
import { call, inDesktop } from './desktop-api';

function allCapabilities(available: boolean): AppCapabilitiesDto {
  return {
    collections: available, export: available, updates: available, quickNote: available,
    launchAtStartup: available, mcp: available, windowControls: available,
  };
}

/** Until the main process answers (or without it: `ng serve`, tests), the user agent decides. */
let current = allCapabilities(typeof navigator === 'undefined' || !isMobileUserAgent(navigator.userAgent));

/** Read once before the app starts: what this platform cannot do is never drawn. */
export async function loadCapabilities(): Promise<void> {
  if (!inDesktop()) {
    return;
  }

  try {
    current = await call<AppCapabilitiesDto>('app_capabilities');
  } catch (error) {
    console.error('[Daftr] Capabilities not read:', error);
  }
}

/** What this platform can do; the interface leaves out the rest. */
@Injectable({ providedIn: 'root' })
export class CapabilitiesService {
  readonly can: Readonly<AppCapabilitiesDto> = current;
}
