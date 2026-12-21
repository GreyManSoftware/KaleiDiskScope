import { createPrivateKey, sign } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

function credentials() {
  const { keychainService } = JSON.parse(readFileSync('packaging/local.json', 'utf8'));
  const item = execFileSync('/usr/bin/security', ['find-generic-password', '-s', keychainService,
    '-a', 'release-cli', '-w'], { encoding: 'utf8', timeout: 15000, stdio: ['ignore', 'pipe', 'ignore'] });
  try {
    const { keyId, privateKey, issuerId } = JSON.parse(Buffer.from(item.trim(), 'base64'));
    const key = createPrivateKey(privateKey);
    if (/^[A-Z0-9]{10}$/.test(keyId) && /^[a-f0-9-]{36}$/i.test(issuerId)
        && key.asymmetricKeyDetails.namedCurve === 'prime256v1') return { key, keyId, issuerId };
  } catch {}
  throw Error('Expected a Keychain team API key in release-cli format.');
}

// Scope each read to one endpoint. Never persist a bearer token or follow redirects.
export async function get(path) {
  const { key, keyId, issuerId } = credentials();
  const iat = Math.floor(Date.now() / 1000);
  const encode = obj => Buffer.from(JSON.stringify(obj)).toString('base64url');
  const data = encode({ alg: 'ES256', kid: keyId, typ: 'JWT' }) + '.' +
    encode({ iss: issuerId, iat, exp: iat + 120, aud: 'appstoreconnect-v1', scope: ['GET ' + path] });
  const sig = sign('sha256', Buffer.from(data), { key, dsaEncoding: 'ieee-p1363' });
  const response = await fetch('https://api.appstoreconnect.apple.com' + path, {
    headers: { Authorization: 'Bearer ' + data + '.' + sig.toString('base64url') },
    signal: AbortSignal.timeout(20000), redirect: 'error'
  });
  if (!response.ok) throw Error('Apple availability lookup failed (HTTP ' + response.status + ')');
  return response.json();
}

// Xcode and notarytool take a path. Keep it outside the checkout for this process only.
export function apple(tool, args, options = {}) {
  const { key, keyId, issuerId } = credentials();
  const dir = mkdtempSync(join(tmpdir(), 'kds-sign-'));
  try {
    const path = join(dir, 'AuthKey_' + keyId + '.p8');
    writeFileSync(path, key.export({ type: 'pkcs8', format: 'pem' }), { mode: 0o600, flag: 'wx' });
    const auth = {
      xcodebuild: ['-authenticationKeyPath', path, '-authenticationKeyID', keyId,
        '-authenticationKeyIssuerID', issuerId, '-allowProvisioningUpdates'],
      notarytool: ['--key', path, '--key-id', keyId, '--issuer', issuerId],
      altool: ['--p8-file-path', path, '--api-key', keyId, '--api-issuer', issuerId]
    };
    return execFileSync('/usr/bin/xcrun', [tool, ...args, ...auth[tool]], {
      encoding: 'utf8', maxBuffer: 16 * 1024 * 1024, ...options
    });
  } catch {
    throw Error(tool + ' failed. Check the local build logs and Apple credentials.');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
