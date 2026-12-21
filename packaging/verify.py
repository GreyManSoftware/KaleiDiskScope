"""Check the exported payload, including install-time permissions, before delivery."""
import datetime
import plistlib
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def output(*args):
    return subprocess.check_output(args, stderr=subprocess.STDOUT)


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def verify_installer(package, dest, team):
    status = output('pkgutil', '--check-signature', package).decode()
    require(re.search(r'(3rd Party Mac Developer Installer|Mac Installer Distribution): .*'
                      + re.escape(f'({team})'), status), 'Wrong Mac installer identity')
    output('pkgutil', '--expand-full', package, dest)
    bom, = dest.rglob('Bom')
    modes = {}
    for row in output('lsbom', '-pfm', bom).decode().splitlines():
        name, value = row.rsplit('\t', 1)
        mode = int(value, 8)
        modes[name] = mode
        if mode & 0o170000 == 0o100000:
            require(mode & 4, 'Unreadable installed file ' + name)
        if mode & 0o170000 == 0o040000:
            require(mode & 5 == 5, 'Inaccessible installed folder ' + name)
    require(modes.get('./KaleiDiskScope.app/Contents/MacOS/KaleiDiskScope', 0) & 1,
            'Installed binary lacks execute permission')


def verify(app, platform, team, bundle, version, build):
    mac = platform != 'ios'
    root = app / 'Contents' if mac else app
    binary = root / 'MacOS/KaleiDiskScope' if mac else root / 'KaleiDiskScope'
    info = plistlib.loads((root / 'Info.plist').read_bytes())
    require((info['CFBundleIdentifier'], info['CFBundleShortVersionString'],
             info['CFBundleVersion']) == (bundle, version, build), 'Wrong bundle or version')
    output('codesign', '--verify', '--strict', '--all-architectures', app)
    details = output('codesign', '-dvv', app).decode()
    require('TeamIdentifier=' + team in details, 'Wrong signing team')
    if mac:
        require(set(output('lipo', '-archs', binary).split()) == {b'arm64', b'x86_64'},
                'Missing universal slices')
    if platform == 'direct':
        require('Authority=Developer ID Application:' in details and 'runtime' in details
                and 'Timestamp=' in details, 'Expected timestamped Developer ID and hardened runtime')
        require(not (root / 'embedded.provisionprofile').exists(), 'Unexpected store profile')
        return
    require('Authority=Apple Distribution:' in details, 'Expected Apple Distribution')
    ent = plistlib.loads(subprocess.check_output(
        ['codesign', '-d', '--entitlements', '-', '--xml', app], stderr=subprocess.DEVNULL))
    key = 'com.apple.application-identifier' if mac else 'application-identifier'
    profile = root / ('embedded.provisionprofile' if mac else 'embedded.mobileprovision')
    data = plistlib.loads(output('security', 'cms', '-D', '-i', profile))
    require(data['ExpirationDate'] > datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None)
            and not data.get('ProvisionedDevices') and not data.get('ProvisionsAllDevices'),
            'Not a current App Store profile')
    for rights in (ent, data['Entitlements']):
        require(rights[key] == team + '.' + bundle and not rights.get('get-task-allow')
                and not rights.get('com.apple.security.get-task-allow'), 'Bad app ID or debugger access')
    if mac:
        expected = plistlib.loads(Path('packaging/Store.entitlements').read_bytes())
        require(expected.items() <= ent.items(), 'Missing sandbox entitlements')
    else:
        require((app / 'PrivacyInfo.xcprivacy').exists(), 'Missing privacy manifest')


if __name__ == '__main__':
    platform, artifact, *metadata = sys.argv[1:]
    with tempfile.TemporaryDirectory() as temp:
        dest = Path(temp) / 'payload'
        if platform == 'mac':
            verify_installer(artifact, dest, metadata[0])
        elif platform in ('ios', 'direct'):
            output('ditto', '-x', '-k', artifact, dest)
        else:
            raise SystemExit('Unknown platform')
        app, = dest.rglob('KaleiDiskScope.app')
        verify(app, platform, *metadata)
        print(platform, 'signature and payload verified')
