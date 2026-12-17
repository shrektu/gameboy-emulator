import { get, set } from "idb-keyval";

const SAVE_PREFIX = "save:";
const BACKUP_SUFFIX = ".bak";

let writeQueue: Promise<void> = Promise.resolve();

function saveKey(romHash: string): string {
  return `${SAVE_PREFIX}${romHash}`;
}

function backupKey(romHash: string): string {
  return `${SAVE_PREFIX}${romHash}${BACKUP_SUFFIX}`;
}

export async function loadSave(romHash: string): Promise<Uint8Array | undefined> {
  const data = await get<Uint8Array>(saveKey(romHash));
  return data ? new Uint8Array(data) : undefined;
}

export function storeSave(romHash: string, data: Uint8Array): Promise<void> {
  const next = writeQueue.then(() => set(saveKey(romHash), data));
  writeQueue = next.catch(() => undefined);
  return next;
}

export function whenWritesSettled(): Promise<void> {
  return writeQueue;
}

export async function backupSave(romHash: string, data: Uint8Array): Promise<void> {
  await set(backupKey(romHash), data);
}
