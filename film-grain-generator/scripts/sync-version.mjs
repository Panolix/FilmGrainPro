import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const PROJECT_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

const VERSION_PATTERN = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

function fail(message) {
  console.error(message);
  process.exit(1);
}

function readJson(filePath) {
  return JSON.parse(readFileSync(filePath, 'utf8'));
}

function writeTextIfChanged(filePath, nextText) {
  const currentText = readFileSync(filePath, 'utf8');
  if (currentText === nextText) {
    return false;
  }

  writeFileSync(filePath, nextText, 'utf8');
  return true;
}

function writeJsonIfChanged(filePath, value) {
  const currentText = readFileSync(filePath, 'utf8');
  const eol = currentText.includes('\r\n') ? '\r\n' : '\n';
  let nextText = `${JSON.stringify(value, null, 2)}\n`;
  if (eol === '\r\n') {
    nextText = nextText.replace(/\n/g, '\r\n');
  }

  if (currentText === nextText) {
    return false;
  }

  writeFileSync(filePath, nextText, 'utf8');
  return true;
}

const version = process.argv[2] ?? process.env.VERSION;
if (!version) {
  fail('Missing version argument. Usage: node scripts/sync-version.mjs <version>');
}

if (!VERSION_PATTERN.test(version)) {
  fail(`Invalid version "${version}". Expected SemVer like 1.2.3 or 1.2.3-beta.1`);
}

const packageJsonPath = resolve(PROJECT_ROOT, 'package.json');
const packageLockPath = resolve(PROJECT_ROOT, 'package-lock.json');
const tauriConfigPath = resolve(PROJECT_ROOT, 'src-tauri', 'tauri.conf.json');
const cargoTomlPath = resolve(PROJECT_ROOT, 'src-tauri', 'Cargo.toml');
const cargoLockPath = resolve(PROJECT_ROOT, 'src-tauri', 'Cargo.lock');
const changedFiles = [];

const packageJson = readJson(packageJsonPath);
packageJson.version = version;
if (writeJsonIfChanged(packageJsonPath, packageJson)) {
  changedFiles.push('package.json');
}

if (existsSync(packageLockPath)) {
  const packageLock = readJson(packageLockPath);
  packageLock.version = version;
  if (packageLock.packages && packageLock.packages['']) {
    packageLock.packages[''].version = version;
  }
  if (writeJsonIfChanged(packageLockPath, packageLock)) {
    changedFiles.push('package-lock.json');
  }
}

const tauriConfig = readJson(tauriConfigPath);
tauriConfig.version = version;
if (writeJsonIfChanged(tauriConfigPath, tauriConfig)) {
  changedFiles.push('src-tauri/tauri.conf.json');
}

const cargoToml = readFileSync(cargoTomlPath, 'utf8');
const packageVersionPattern = /(\[package\][\s\S]*?\nversion\s*=\s*")[^"]+(")/m;
if (!packageVersionPattern.test(cargoToml)) {
  fail('Could not find [package] version in src-tauri/Cargo.toml');
}

const updatedCargoToml = cargoToml.replace(packageVersionPattern, `$1${version}$2`);
if (writeTextIfChanged(cargoTomlPath, updatedCargoToml)) {
  changedFiles.push('src-tauri/Cargo.toml');
}

if (existsSync(cargoLockPath)) {
  const cargoTomlCurrent = readFileSync(cargoTomlPath, 'utf8');
  const nameMatch = cargoTomlCurrent.match(/\[package\][\s\S]*?\nname\s*=\s*"([^"]+)"/);
  if (nameMatch) {
    const cargoName = nameMatch[1].replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const cargoLock = readFileSync(cargoLockPath, 'utf8');
    const lockPattern = new RegExp(
      `(\\[\\[package\\]\\]\\r?\\nname = "${cargoName}"\\r?\\nversion = ")[^"]+(")`
    );
    if (lockPattern.test(cargoLock)) {
      const updatedCargoLock = cargoLock.replace(lockPattern, `$1${version}$2`);
      if (writeTextIfChanged(cargoLockPath, updatedCargoLock)) {
        changedFiles.push('src-tauri/Cargo.lock');
      }
    }
  }
}

const readmePath = resolve(PROJECT_ROOT, '..', 'README.md');
if (existsSync(readmePath)) {
  const readme = readFileSync(readmePath, 'utf8');
  const updatedReadme = readme
    .replace(
      /(\[FilmGrainPro v)[^\]]+(\]\(https:\/\/github\.com\/Panolix\/FilmGrainPro\/releases\/tag\/v)[^)]+(\))/g,
      `$1${version}$2${version}$3`
    )
    .replace(/(\[patch notes\]\(docs\/releases\/v)[^)]+(\.md\))/g, `$1${version}$2`)
    .replace(
      /(Installers for \*\*v)[^*]+(\*\* are available on the \[Releases\]\(https:\/\/github\.com\/Panolix\/FilmGrainPro\/releases\/tag\/v)[^)]+(\) page:)/,
      `$1${version}$2${version}$3`
    )
    .replace(
      /FilmGrainPro-[0-9A-Za-z.-]+?-(windows|macos|linux)/g,
      `FilmGrainPro-${version}-$1`
    );
  if (writeTextIfChanged(readmePath, updatedReadme)) {
    changedFiles.push('README.md');
  }
}

console.log(`Synchronized project versions to ${version}`);
if (changedFiles.length > 0) {
  console.log(`Updated files: ${changedFiles.join(', ')}`);
} else {
  console.log('No file updates were needed.');
}
