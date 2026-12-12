import { invoke } from "@tauri-apps/api/core";

export interface DiskInfo {
  name: string;
  mount: string;
  total: number;
  available: number;
  removable: boolean;
}

export interface Snapshot {
  cpu: number;
  cpuCount: number;
  memUsed: number;
  memTotal: number;
  disks: DiskInfo[];
  netRx: number;
  netTx: number;
  battery: { percent: number; charging: boolean; plugged: boolean } | null;
  uptime: number;
}

export const systemSnapshot = () => invoke<Snapshot>("system_snapshot");

export function pickDisk(disks: DiskInfo[], mode: string): DiskInfo | undefined {
  const fixed = disks.filter((d) => !d.removable);
  if (mode === "fullest") {
    return [...fixed].sort((a, b) => b.total - b.available - (a.total - a.available) || 0)[0];
  }
  return fixed.find((d) => /^c:\\?$/i.test(d.mount)) ?? fixed[0];
}
