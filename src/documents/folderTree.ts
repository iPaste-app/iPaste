import type { Entry, Folder } from "./api";

export function groupDocuments(
  folders: Folder[],
  entries: Entry[],
  unfiled: string,
  searching: boolean,
) {
  const groups = new Map<
    string | null,
    { id: string | null; name: string; entries: Entry[] }
  >();
  groups.set(null, { id: null, name: unfiled, entries: [] });
  for (const folder of folders)
    groups.set(folder.id, { ...folder, entries: [] });

  // Folder and document updates can arrive separately; never drop an orphaned entry.
  for (const entry of entries)
    (groups.get(entry.folder) ?? groups.get(null)!).entries.push(entry);
  return [...groups.values()].filter(
    (group) => !searching || group.entries.length > 0,
  );
}
