import type { CloudAdoptedDto } from '../bindings/CloudAdoptedDto';
import type { CloudDeviceDto } from '../bindings/CloudDeviceDto';
import type { CloudJoinDto } from '../bindings/CloudJoinDto';
import type { CloudLinkDto } from '../bindings/CloudLinkDto';
import type { CloudOverviewDto } from '../bindings/CloudOverviewDto';
import type { CloudRequestDto } from '../bindings/CloudRequestDto';
import type { CloudStatusDto } from '../bindings/CloudStatusDto';

/** The DTOs of the cloud sync (crate `presentation`, `dto/cloud.rs`), under the names the renderer uses. */
export type CloudOverview = CloudOverviewDto;
export type CloudStatus = CloudStatusDto;
export type CloudDevice = CloudDeviceDto;
export type CloudRequest = CloudRequestDto;
export type CloudLink = CloudLinkDto;
export type CloudJoin = CloudJoinDto;
export type CloudAdopted = CloudAdoptedDto;

/** How a state of the cloud is shown. */
export interface CloudIndicator {
  tone: 'ok' | 'busy' | 'off' | 'warning' | 'error';
  label: string;
  /** What is wrong and what to do about it; `null` when all is well. */
  detail: string | null;
}

/** Dialogs of the cloud shown above the settings. */
export type CloudDialog = 'link' | 'recovery' | 'newRecovery';
