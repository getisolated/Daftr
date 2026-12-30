import { Injectable } from '@angular/core';
import { call } from './desktop-api';

export type CameraPermission = 'granted' | 'denied';

/** Camera of a phone reading QR codes (`tauri-plugin-barcode-scanner`, absent on a computer). */
@Injectable({ providedIn: 'root' })
export class BarcodeScannerService {
  /** Asks for the camera; the system answers by itself once the user made their choice. */
  async requestPermission(): Promise<CameraPermission> {
    const { camera } = await call<{ camera: string }>('plugin:barcode-scanner|request_permissions');
    return camera === 'granted' ? 'granted' : 'denied';
  }

  async hasPermission(): Promise<boolean> {
    const { camera } = await call<{ camera: string }>('plugin:barcode-scanner|check_permissions');
    return camera === 'granted';
  }

  /** Content of the first QR code seen; rejects once cancelled. The camera shows behind the page, which must let it through. */
  async scanQrCode(): Promise<string> {
    const { content } = await call<{ content: string }>('plugin:barcode-scanner|scan', { formats: ['QR_CODE'], windowed: true });
    return content;
  }

  cancel(): Promise<void> {
    return call('plugin:barcode-scanner|cancel');
  }

  /** Settings of the app in the system, where a refused permission is given back. */
  openAppSettings(): Promise<void> {
    return call('plugin:barcode-scanner|open_app_settings');
  }
}
