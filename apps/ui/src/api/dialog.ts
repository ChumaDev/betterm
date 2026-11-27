// The native file pickers (docs/DESIGN.md section 5.10). Inside Tauri they call the dialog plugin, which is version 2
// (the stable line). In the browser there is no native dialog, so each picker returns null. A caller that gets null
// from the browser uses a fixed file name instead, and it gets null from a cancel too, so it checks isNativeDialogAvailable.
import { open, save } from '@tauri-apps/plugin-dialog';
import { isTauriRuntime } from './client';

/** True when a native dialog exists. In the browser the pickers always return null. */
export function isNativeDialogAvailable(): boolean {
  return isTauriRuntime();
}

/** Asks for a local file to upload. Returns its path, or null when the user cancels or no native dialog exists. */
export async function pickFileToUpload(title: string): Promise<string | null> {
  if (!isNativeDialogAvailable()) return null;
  const picked = await open({ multiple: false, directory: false, title });
  return typeof picked === 'string' ? picked : null;
}

/** Asks where to save a download. Returns the chosen path, or null when cancelled or when no native dialog exists. */
export async function pickSaveLocation(suggestedName: string, title: string): Promise<string | null> {
  if (!isNativeDialogAvailable()) return null;
  const picked = await save({ defaultPath: suggestedName, title });
  return picked ?? null;
}
