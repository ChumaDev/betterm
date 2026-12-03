// The vault screens that replace the app shell until the vault is unlocked (docs/DESIGN.md sections 5.2 to 5.4): create,
// unlock and restore with a recovery code. Each screen lives in its own module. This file re-exports them, so importers
// keep the './VaultScreens' path.
export { VaultBanner, VaultField, VaultShell } from './VaultPrimitives';
export type { VaultFieldProps } from './VaultPrimitives';
export { CreateVault } from './CreateVault';
export { RestoreVault } from './RestoreVault';
export { UnlockVault } from './UnlockVault';
