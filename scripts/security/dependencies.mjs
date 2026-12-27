import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { root } from '../lib/paths.mjs';

const read = (file) => readFileSync(path.join(root, file), 'utf8');
const files = (directory) =>
  readdirSync(path.join(root, directory), { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? files(`${directory}/${entry.name}`) : [`${directory}/${entry.name}`],
  );
const manifest = read('apps/desktop/src-tauri/Cargo.toml');
const lock = read('apps/desktop/src-tauri/Cargo.lock');
/** Vendored crate overrides: each file matches its reviewed manifest and Cargo locks the local copy. */
for (const { crate, label } of [
  { crate: 'glib', label: 'GLib' },
  { crate: 'faster-hex', label: 'faster-hex' },
  { crate: 'whisper-rs-sys', label: 'whisper-rs-sys' },
]) {
  const directory = `patches/${crate}`;
  const provenance = JSON.parse(read(`${directory}/provenance.json`));
  const retained = files(directory)
    .filter(
      (file) =>
        !file.endsWith('/provenance.json') &&
        !file.includes('/target/') &&
        !file.endsWith('/Cargo.lock'),
    )
    .sort();
  if (JSON.stringify(retained) !== JSON.stringify(Object.keys(provenance.files).sort()))
    throw new Error(`Vendored ${label} files differ from the reviewed manifest.`);
  for (const file of retained) {
    const hash = createHash('sha256').update(read(file).replaceAll('\r\n', '\n')).digest('hex');
    if (hash !== provenance.files[file])
      throw new Error(`Vendored ${label} checksum mismatch: ${file}`);
  }
  const locked = lock
    .split('[[package]]')
    .find((block) => new RegExp(`^name = "${crate}"$`, 'm').test(block));
  if (
    !manifest.includes(`${crate} = { path = "../../../${directory}" }`) ||
    !locked ||
    /^source =/m.test(locked) ||
    !new RegExp(`^version = "${provenance.version.replaceAll('.', '\\.')}"$`, 'm').test(locked)
  )
    throw new Error(`The patched ${label} source is not locked.`);
}
if (process.argv.includes('--patch-only')) {
  console.log('Vendored crate provenance and source overrides verified.');
  process.exit(0);
}
const runJson = (command, args) => {
  const result = spawnSync(command, args, {
    cwd: root,
    encoding: 'utf8',
    windowsHide: true,
    maxBuffer: 32 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  let value;
  try {
    value = JSON.parse(result.stdout);
  } catch {
    throw new Error(`Audit did not return JSON: ${result.stderr || result.stdout}`);
  }
  return { value, status: result.status };
};
const pnpm = process.env.npm_execpath;
if (!pnpm || !/\.[cm]?js$/i.test(pnpm)) throw new Error('Run with pnpm check:dependencies.');
const js = runJson(process.execPath, [pnpm, 'audit', '--json']);
if (
  js.status !== 0 ||
  !js.value.metadata ||
  Object.values(js.value.metadata.vulnerabilities).some((count) => count > 0)
)
  throw new Error(
    `JavaScript dependency audit failed: ${JSON.stringify(js.value.metadata ?? js.value.error)}`,
  );
const rust = runJson(process.env.CARGO_AUDIT || 'cargo-audit', [
  'audit',
  '--file',
  'apps/desktop/src-tauri/Cargo.lock',
  '--json',
]);
const policy = JSON.parse(read('scripts/security/dependency-policy.json'));
const accepted = (rules, found) =>
  rules.some(
    (rule) =>
      rule.package === found.package.name &&
      rule.version === found.package.version &&
      rule.advisory === found.advisory.id,
  );
const vulnerable = rust.value.vulnerabilities?.list;
// cargo-audit exits non-zero whenever it finds a vulnerability, accepted or not.
if (!vulnerable || (rust.status !== 0 && !vulnerable.length))
  throw new Error(
    `Rust dependency audit failed: ${JSON.stringify(rust.value.vulnerabilities ?? rust.value.error)}`,
  );
const unreviewed = vulnerable.filter((found) => !accepted(policy.rustVulnerabilities, found));
if (unreviewed.length)
  throw new Error(
    `Rust dependency audit failed: ${unreviewed
      .map(
        (found) =>
          `${found.advisory.id} ${found.package.name} ${found.package.version} (${found.advisory.title})`,
      )
      .join('; ')}`,
  );
const warnings = Object.values(rust.value.warnings ?? {}).flat();
for (const warning of warnings) {
  if (warning.kind !== 'unmaintained' || !accepted(policy.rustWarnings, warning))
    throw new Error(
      `Unreviewed Rust advisory: ${warning.advisory?.id ?? warning.kind} (${warning.package?.name})`,
    );
}
console.log(
  `Dependency audits passed; ${vulnerable.length} accepted Rust vulnerabilities and ${warnings.length} tracked upstream maintenance warnings.`,
);
