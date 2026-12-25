// Kinds of virtual folders (v0.7): static folders are filled by hand, dynamic folders by their query.

import type { FolderInfo } from "../api/types";

/** Dynamic folder (saved search). */
export function isDynamic(folder: Pick<FolderInfo, "kind">): boolean {
  return folder.kind === "dynamic";
}

/** Folders whose messages can be added or removed by hand. */
export function staticFolders<T extends Pick<FolderInfo, "kind">>(folders: readonly T[]): T[] {
  return folders.filter((f) => !isDynamic(f));
}
