import { get, set, setMany } from "idb-keyval";

const SAVE_PREFIX = "save:";
const STATE_PREFIX = "state:";
const BACKUP_SUFFIX = ".bak";
const BEFORE_LOAD_SUFFIX = ".before-load";

export type SlotNumber = 1 | 2 | 3 | 4;

export const BACKUP_COUNT = 3;

export interface BackupEntry {
  madeAt: number;
  data: Uint8Array;
}

export const SLOT_NUMBERS: readonly SlotNumber[] = [1, 2, 3, 4];

let writeQueue: Promise<void> = Promise.resolve();

function saveKey(romHash: string): string {
  return `${SAVE_PREFIX}${romHash}`;
}

function backupKey(romHash: string): string {
  return `${SAVE_PREFIX}${romHash}${BACKUP_SUFFIX}`;
}

function beforeLoadKey(romHash: string): string {
  return `${SAVE_PREFIX}${romHash}${BEFORE_LOAD_SUFFIX}`;
}

function slotKey(romHash: string, slot: SlotNumber): string {
  return `${STATE_PREFIX}${romHash}:${slot}`;
}

async function read(key: string): Promise<Uint8Array | undefined> {
  const data = await get<Uint8Array>(key);
  return data ? new Uint8Array(data) : undefined;
}

function queuedWrite(key: string, data: Uint8Array): Promise<void> {
  const next = writeQueue.then(() => set(key, data));
  writeQueue = next.catch(() => undefined);
  return next;
}

export function loadSave(romHash: string): Promise<Uint8Array | undefined> {
  return read(saveKey(romHash));
}

export function storeSave(romHash: string, data: Uint8Array): Promise<void> {
  return queuedWrite(saveKey(romHash), data);
}

export function whenWritesSettled(): Promise<void> {
  return writeQueue;
}

export async function backupSave(romHash: string, data: Uint8Array): Promise<void> {
  await set(backupKey(romHash), data);
}

async function readBackups(romHash: string): Promise<BackupEntry[]> {
  const list = await get<BackupEntry[]>(beforeLoadKey(romHash));
  if (!Array.isArray(list)) {
    return [];
  }
  return list.map((entry) => ({ madeAt: entry.madeAt, data: new Uint8Array(entry.data) }));
}

export async function loadBackups(romHash: string): Promise<BackupEntry[]> {
  await writeQueue;
  return readBackups(romHash);
}

export function addBackup(
  romHash: string,
  entry: BackupEntry,
  isDuplicate: (newest: Uint8Array) => boolean,
): Promise<void> {
  const next = writeQueue.then(async () => {
    const list = await readBackups(romHash);
    const newest = list[0];
    if (newest && isDuplicate(newest.data)) {
      return;
    }
    await set(beforeLoadKey(romHash), [entry, ...list].slice(0, BACKUP_COUNT));
  });
  writeQueue = next.catch(() => undefined);
  return next;
}

export interface BackupSwap {
  chosen: BackupEntry;
  current: BackupEntry;
  isCurrent: (saved: Uint8Array) => boolean;
}

function sameBytes(left: Uint8Array, right: Uint8Array): boolean {
  return left.length === right.length && left.every((byte, index) => byte === right[index]);
}

export function swapBackup(romHash: string, swap: BackupSwap): Promise<BackupEntry[]> {
  const next = writeQueue.then(async () => {
    const list = await readBackups(romHash);
    const position = list.findIndex(
      (entry) => entry.madeAt === swap.chosen.madeAt && sameBytes(entry.data, swap.chosen.data),
    );
    if (position < 0) {
      throw new Error("the backup list changed, try again");
    }
    const kept = list.filter((_, index) => index !== position);
    const merged = kept.some((entry) => swap.isCurrent(entry.data))
      ? kept
      : [swap.current, ...kept];
    await setMany([
      [saveKey(romHash), swap.chosen.data],
      [beforeLoadKey(romHash), merged],
    ]);
    return merged;
  });
  writeQueue = next.catch(() => undefined);
  return next;
}

export async function loadSlot(romHash: string, slot: SlotNumber): Promise<Uint8Array | undefined> {
  await writeQueue;
  return read(slotKey(romHash, slot));
}

export function storeSlot(romHash: string, slot: SlotNumber, data: Uint8Array): Promise<void> {
  return queuedWrite(slotKey(romHash, slot), data);
}
