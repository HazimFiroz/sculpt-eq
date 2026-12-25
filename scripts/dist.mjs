// Builds the installer: npm run dist
//
// Installed copies only accept updates signed with the maintainer's key. Without that key in TAURI_SIGNING_PRIVATE_KEY the
// installer is built all the same, only without the signature for the updater. (Releases: scripts/release.mjs, which
// refuses to go on without the key.)
import { spawnSync } from 'node:child_process';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..'), signed = !!process.env.TAURI_SIGNING_PRIVATE_KEY;
if (!signed) console.log('No updater signing key: building the installer without update signatures.');
const unsigned = ['--config', JSON.stringify({ bundle: { createUpdaterArtifacts: false } })];
const r = spawnSync(process.execPath, [join(root, 'node_modules', '@tauri-apps', 'cli', 'tauri.js'), 'build', ...(signed ? [] : unsigned), ...process.argv.slice(2)], { cwd: root, stdio: 'inherit' });
if (r.error) console.error(r.error.message);
process.exit(r.status ?? 1);
