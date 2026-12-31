import { ApplicationConfig, ErrorHandler, Injectable, inject, provideAppInitializer } from '@angular/core';
import { ImagePolicyService } from './core/services/image-policy.service';

@Injectable()
class GlobalErrorHandler implements ErrorHandler {
  handleError(error: unknown): void {
    console.error('[Daftr] Unhandled error:', error);
  }
}

export const appConfig: ApplicationConfig = {
  providers: [
    { provide: ErrorHandler, useClass: GlobalErrorHandler },
    // Before the first note is rendered: an image already requested cannot be refused any more
    provideAppInitializer(() => inject(ImagePolicyService).start()),
  ]
};
