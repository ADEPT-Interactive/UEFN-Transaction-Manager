import path from 'node:path';
import { createRequire } from 'node:module';
import type { BrowserWindow, dialog } from 'electron';
import type { DistributionMode } from './distributionMode.js';

export interface MigrationChoice { filename: string | null; review: boolean }
interface BridgeEntry {
  chooseTarget(options: { target: BrowserWindow; project: string; content: string; dialog: typeof dialog }): Promise<MigrationChoice>;
  dashboardURL(url: string, choice: MigrationChoice): string;
  offer(options: {
    target: BrowserWindow; descriptor: string; content: string; origin: string;
    expectedTarget: string | null; legacy: string; lane: string; pin: string;
    userData: string; stillCurrent: () => boolean; stopBridge: () => Promise<void>;
    finish: () => Promise<void>; dialog: typeof dialog;
  }): Promise<void>;
}
export interface PublicMigration { entry: BridgeEntry; lane: string; pin: string }
interface RouteGate {
  eligible(options: {
    packaged: boolean; platform: string; version: string; distribution: DistributionMode;
    updateStatus: string; dirty: boolean; stopping: boolean; testing: boolean; reviewActive: boolean;
  }): boolean;
  checkedPayload(executable: string, distribution: DistributionMode): { lane: string; pin: string } | null;
}

export function loadPublicMigration(options: {
  appRoot: string; executable: string; packaged: boolean; platform: string; version: string;
  distribution: DistributionMode; updateStatus: string; dirty: boolean;
  stopping: boolean; testing: boolean; reviewActive: boolean;
}): PublicMigration | null {
  // Do not even locate the migration modules in pre-bridge releases or development.
  if (!options.packaged || options.platform !== 'win32' || options.version !== '4.7.0') return null;
  try {
    const load = createRequire(path.join(options.appRoot, 'dist-electron', 'main.cjs'));
    const directory = path.join(options.appRoot, 'dist-electron', 'utm5-migration');
    const gate = load(path.join(directory, 'public_route.cjs')) as RouteGate;
    if (!gate.eligible(options)) return null;
    const payload = gate.checkedPayload(options.executable, options.distribution);
    if (!payload) return null;
    const entry = load(path.join(directory, 'entry.cjs')) as BridgeEntry;
    return { entry, ...payload };
  } catch { return null; }
}
