import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { closeSync, copyFileSync, mkdirSync, mkdtempSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { apple, get } from './apple.mjs';
import { bundle, checkAvailability } from './availability.mjs';

const repo = 'GreyManSoftware/KaleiDiskScope';
const run = (cmd, ...args) => execFileSync(cmd, args, { encoding: 'utf8', stdio: ['ignore','pipe','inherit'] }).trim();
const read = file => readFileSync(file, 'utf8');
const sha = run('git', 'rev-parse', 'HEAD');
const root = resolve('dist/releases', sha);
const cfg = read('ios/Configuration.xcconfig');
const version = read('Cargo.toml').match(/^version = "([0-9]+\.[0-9]+\.[0-9]+)"/m)[1];
const build = cfg.match(/^CURRENT_PROJECT_VERSION = (\d+)$/m)[1];
const direct = 'KaleiDiskScope-macOS-universal.zip';
const linux = 'KaleiDiskScope-linux-x86_64.tar.gz';
const windows = 'KaleiDiskScope-windows-x86_64.exe';
const hash = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const fileFor = platform => ({ ios: 'KaleiDiskScope.ipa', mac: 'KaleiDiskScope.pkg', direct })[platform];

function team() {
  return read('ios/Local.xcconfig').match(/^DEVELOPMENT_TEAM\s*=\s*([A-Z0-9]{10})\s*$/m)[1];
}
function clean() {
  if (run('git', 'status', '--porcelain') || run('git', 'rev-parse', 'HEAD') !== sha)
    throw Error('Release requires a clean checkout at a single commit.');
}
function verify(platform, file) {
  execFileSync('python3', ['packaging/verify.py', platform, file, team(), bundle, version, build], { stdio: 'inherit' });
}
function record(platform, file) {
  clean();
  verify(platform, file);
  const name = fileFor(platform);
  copyFileSync(file, join(root, name));
  writeFileSync(join(root, name + '.sha256'), hash(file));
  console.log('Ready:', join(root, name));
}
function checked(platform) {
  const file = join(root, fileFor(platform));
  if (read(file + '.sha256') !== hash(file)) throw Error('Package changed after signing');
  verify(platform, file);
  return file;
}
function store(platform) {
  const mac = platform === 'mac';
  const work = mkdtempSync(join(root, platform + '-'));
  const archive = join(work, 'KaleiDiskScope.xcarchive');
  const log = join(work, 'build.log');
  const fd = openSync(log, 'wx', 0o600);
  console.log('Archiving', platform, '— local log', log);
  process.umask(0o022);
  try {
    const opts = { stdio: ['ignore', fd, fd] };
    apple('xcodebuild', ['-project', mac ? 'packaging/MacStore.xcodeproj' : 'ios/KaleiDiskScope.xcodeproj',
      '-scheme', 'KaleiDiskScope', '-configuration', 'Release', '-destination', 'generic/platform=' + (mac ? 'macOS' : 'iOS'),
      '-derivedDataPath', resolve('target', mac ? 'macstore' : 'ios'), '-archivePath', archive,
      'MARKETING_VERSION=' + version, 'CURRENT_PROJECT_VERSION=' + build, 'archive'], opts);
    apple('xcodebuild', ['-exportArchive', '-archivePath', archive, '-exportPath', join(work, 'export'),
      '-exportOptionsPlist', resolve('packaging/ExportOptions.plist')], opts);
  } finally {
    closeSync(fd);
  }
  record(platform, join(work, 'export', fileFor(platform)));
}
function signDirect(notarize) {
  const dir = mkdtempSync(join(root, 'direct-'));
  const app = join(dir, 'KaleiDiskScope.app');
  const zip = join(dir, 'signed.zip');
  const ids = run('security', 'find-identity', '-v', '-p', 'codesigning').split('\n')
    .filter(line => line.includes('"Developer ID Application:') && line.includes('(' + team() + ')'));
  if (ids.length !== 1) throw Error('Expected one matching Developer ID Application identity.');
  run('bash', 'packaging/macos.sh', 'direct', app);
  run('codesign', '--force', '--options', 'runtime', '--timestamp', '--sign', ids[0].match(/[A-F0-9]{40}/)[0], app);
  run('ditto', '-c', '-k', '--keepParent', app, zip);
  verify('direct', zip);
  if (!notarize) return console.log('Signed only:', zip);
  clean();
  console.log('Waiting for Apple notarization…');
  const result = apple('notarytool', ['submit', zip, '--wait', '--output-format', 'json']);
  writeFileSync(join(dir, 'notary.json'), result);
  if (JSON.parse(result).status !== 'Accepted') throw Error('Apple did not accept this package.');
  run('xcrun', 'stapler', 'staple', app);
  const final = join(dir, direct);
  run('ditto', '-c', '-k', '--keepParent', app, final);
  verifyTicket(final);
  record('direct', final);
}
function verifyTicket(file) {
  const dest = mkdtempSync(join(root, 'stapled-'));
  run('ditto', '-x', '-k', file, dest);
  const app = join(dest, 'KaleiDiskScope.app');
  run('xcrun', 'stapler', 'validate', app);
  run('spctl', '--assess', '--type', 'execute', app);
}
function draft(id) {
  if (!/^\d+$/.test(id)) throw Error('Pass the successful release candidate run number.');
  const api = path => JSON.parse(run('gh', 'api', 'repos/' + repo + path));
  const job = api('/actions/runs/' + id);
  if (job.event !== 'workflow_dispatch' || job.path !== '.github/workflows/release.yml' ||
      job.head_branch !== 'main' || job.head_sha !== sha || job.conclusion !== 'success' ||
      api('/commits/main').sha !== sha) throw Error('Expected a successful release candidate at the current main commit.');
  const file = checked('direct');
  verifyTicket(file);
  const dir = mkdtempSync(join(root, 'draft-'));
  copyFileSync(file, join(dir, direct));
  for (const [artifact, name] of [['linux', linux], ['windows-signed', windows]]) {
    run('gh', 'run', 'download', id, '-R', repo, '-n', artifact, '-D', dir);
    run('gh', 'attestation', 'verify', join(dir, name), '-R', repo, '--source-digest', sha,
      '--source-ref', 'refs/heads/main', '--signer-workflow', repo + '/' + job.path, '--deny-self-hosted-runners');
  }
  const files = [direct, linux, windows].map(name => join(dir, name));
  const sums = join(dir, 'SHA256SUMS');
  writeFileSync(sums, files.map(file => hash(file) + '  ' + file.slice(dir.length+1) + '\n').join(''));
  clean();
  console.log(run('gh', 'release', 'create', 'v' + version, ...files, sums, '-R', repo, '--target', sha,
    '--draft', '--generate-notes', '--title', 'KaleiDiskScope ' + version));
}
async function main([action, arg]) {
  if (!cfg.includes('MARKETING_VERSION = ' + version + '\n') ||
      !read('core/Cargo.toml').includes('version = "' + version + '"\n'))
    throw Error('Synchronize Cargo and Xcode versions.');
  if (action === 'regions') {
    await checkAvailability(get);
    return console.log('App Store availability matches the reviewed list.');
  }
  clean();
  mkdirSync(root, { recursive: true, mode: 0o700 });
  if (action === 'store') {
    store('ios');
    store('mac');
  } else if (action === 'sign' || action === 'notarize') {
    signDirect(action === 'notarize');
  } else if (action === 'draft') {
    draft(arg);
  } else if (['validate', 'upload'].includes(action) && ['ios', 'mac'].includes(arg)) {
    const file = checked(arg);
    await checkAvailability(get);
    apple('altool', ['--validate-app', file], { stdio: 'inherit' });
    if (action === 'upload') {
      await checkAvailability(get);
      apple('altool', ['--upload-package', checked(arg)], { stdio: 'inherit' });
      await checkAvailability(get);
    }
  } else throw Error('Use store, regions, validate ios|mac, upload ios|mac, sign, notarize or draft RUN_ID.');
}
main(process.argv.slice(2)).catch(error => {
  console.error(error.message.split('\n')[0]);
  process.exitCode = 1;
});
