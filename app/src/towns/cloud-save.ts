import { townFile } from './file.ts';
import { unpack, type Save } from './storage.ts';

export function pending(save: Save, user: string) {
  return save.raw === undefined && save.link?.owner === user && save.link.revision !== save.revision;
}

export async function snapshot(save: Save, build: string) {
  const town = await unpack(save);
  const format = new DataView(town.game.buffer, town.game.byteOffset, town.game.byteLength).getUint32(0, true);
  const body = new Blob([townFile(town, save.name)], { type: 'application/json' });
  if (body.size > 50 * 1024 * 1024) throw new Error('size');
  return {
    body,
    metadata: { id: save.link?.id, title: save.name, people: town.people, format, build, revision: save.revision },
  };
}

export interface Backup {
  path: string;
  id: string;
  format: number;
  title: string;
  savedAt: string;
  revision: string;
}

// The server lists newest first. Other devices have their own history.
export function obsolete(rows: Backup[], id: string, format: number) {
  return rows.filter(row => row.id === id && row.format === format).slice(3).map(row => row.path);
}
