// Build a signed release and the latest.json that installed copies check for updates.
//
//   node scripts/release.mjs 0.3.1 --notes "What changed"            build into release/0.3.1/ (nothing is uploaded)
//   node scripts/release.mjs 0.3.1 --notes-file notes.md --publish   also create the GitHub release v0.3.1 (needs gh)
//
// Signing uses the private key at %USERPROFILE%\.tauri\sculpt-eq-updater.key (or TAURI_SIGNING_PRIVATE_KEY).
// Installed copies only accept updates signed with it. Keep it private and backed up.
// For testing, --endpoint <url> builds with a different update address (e.g. a local test server).
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { homedir } from 'node:os';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2), flag = n => args.includes(n), opt = n => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : undefined; };
const version = args[0];
if (!/^\d+\.\d+\.\d+$/.test(version || '')) { console.error('usage: node scripts/release.mjs <x.y.z> [--notes text | --notes-file file] [--publish] [--endpoint url] [--download-base url]'); process.exit(1); }
const notes = opt('--notes-file') ? readFileSync(opt('--notes-file'), 'utf8').trim() : (opt('--notes') || `Sculpt EQ ${version}`);
const repo = 'HazimFiroz/sculpt-eq', tag = `v${version}`;

// 1. one version everywhere: tauri.conf.json, the Cargo workspace and package.json
const confPath = join(root, 'src-tauri', 'tauri.conf.json'), conf = JSON.parse(readFileSync(confPath, 'utf8'));
const savedConf = readFileSync(confPath, 'utf8');
conf.version = version;
if (opt('--endpoint')) conf.plugins.updater.endpoints = [opt('--endpoint')];
if (opt('--endpoint') && opt('--endpoint').startsWith('http://')) conf.plugins.updater.dangerousInsecureTransportProtocol = true; // local tests only
writeFileSync(confPath, JSON.stringify(conf, null, 2) + '\n');
const cargoPath = join(root, 'Cargo.toml');
writeFileSync(cargoPath, readFileSync(cargoPath, 'utf8').replace(/(\[workspace\.package\][^[]*?version = ")[^"]+"/, `$1${version}"`));
const pkgPath = join(root, 'package.json'), pkg = JSON.parse(readFileSync(pkgPath, 'utf8')); pkg.version = version;
writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + '\n');

// 2. build and sign
const key = process.env.TAURI_SIGNING_PRIVATE_KEY || join(homedir(), '.tauri', 'sculpt-eq-updater.key');
if (!process.env.TAURI_SIGNING_PRIVATE_KEY && !existsSync(key)) { console.error('Signing key not found at ' + key); process.exit(1); }
const env = { ...process.env, TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD || '' };
try {
  execFileSync(process.platform === 'win32' ? 'npx.cmd' : 'npx', ['tauri', 'build'], { cwd: root, env, stdio: 'inherit', shell: process.platform === 'win32' });
} finally {
  if (opt('--endpoint')) writeFileSync(confPath, savedConf.replace(/"version": "[^"]+"/, `"version": "${version}"`)); // test address never stays in the config
}

// 3. collect the installer + signature under a stable name, and write latest.json
const target = process.env.CARGO_TARGET_DIR || join(root, 'target');
const built = join(target, 'release', 'bundle', 'nsis', `Sculpt EQ_${version}_x64-setup.exe`);
const out = join(root, 'release', version), exe = `Sculpt-EQ-Setup-${version}.exe`;
mkdirSync(out, { recursive: true });
copyFileSync(built, join(out, exe)); copyFileSync(built + '.sig', join(out, exe + '.sig'));
const base = opt('--download-base') || `https://github.com/${repo}/releases/download/${tag}`;
const latest = { version, notes, pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature: readFileSync(built + '.sig', 'utf8').trim(), url: `${base}/${exe}` } } };
writeFileSync(join(out, 'latest.json'), JSON.stringify(latest, null, 2) + '\n');
console.log(`\nrelease/${version}/: ${exe}, ${exe}.sig, latest.json`);

// 4. optionally publish (latest.json must be attached to the release marked Latest: that is what the app checks)
if (flag('--publish')) {
  writeFileSync(join(out, 'notes.md'), notes + '\n');
  execFileSync('gh', ['release', 'create', tag, join(out, exe), join(out, exe + '.sig'), join(out, 'latest.json'), '--repo', repo, '--title', `Sculpt EQ ${version}`, '--notes-file', join(out, 'notes.md'), '--latest'], { stdio: 'inherit' });
  console.log(`Published ${tag}. Installed copies will offer it within a few hours, or straight away from Settings > Check for updates.`);
} else console.log('Not published (add --publish to create the GitHub release).');
