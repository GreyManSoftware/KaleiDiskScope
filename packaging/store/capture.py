"""Record the sample library on fresh, disposable simulators. No Apple credentials required."""
import argparse
import os
from pathlib import Path
import re
import signal
import subprocess as sp
import tempfile

ROOT = Path(__file__).resolve().parents[2]
DEVICES = {
    'iPhone': ('iPhone-18-Pro-Max', '886:1920'),
    'iPhoneMedium': ('iPhone-18-Pro', '886:1920'),
    'iPad': ('iPad-Pro-13-inch-M5-12GB', '1200:1600'),
    'Duo': ('iPhone-Duo', '1920:886'),
}


def sim(*args):
    return ['xcrun', 'simctl', *args]


def capture(device, label, work):
    test = ['xcodebuild', '-project', 'ios/KaleiDiskScope.xcodeproj', '-scheme', 'KaleiDiskScope',
            '-configuration', 'Debug', '-destination', 'platform=iOS Simulator,id=' + device,
            '-derivedDataPath', ROOT / 'target/store-capture', '-parallel-testing-enabled', 'NO',
            'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG STORE_CAPTURE', 'test',
            '-only-testing:DuoTests/StoreCapture/testPreview']
    recording = None
    with sp.Popen(test, stdout=sp.PIPE, stderr=sp.STDOUT, text=True) as process:
        try:
            for line in process.stdout:
                if 'error:' in line or 'TEST FAILED' in line:
                    print(line.rstrip())
                match = re.search("Added attachment named 'store-([a-zA-Z]+)'", line)
                if not match:
                    continue
                name = match[1]
                print(label, name, flush=True)
                display = []
                if label == 'Duo':
                    display = ['--display=1' if name == 'Cover' else '--display=3']
                io = sim('io', device)
                if name == 'Skyline':
                    recording = sp.Popen([*io, 'recordVideo', '--codec=h264', '--mask=ignored',
                                          *display, work / 'raw.mov'])
                if name == 'Stop':
                    recording.send_signal(signal.SIGINT)
                    if recording.wait(timeout=30):
                        raise RuntimeError('Recording failed')
                    recording = None
                    continue
                sp.run([*io, 'screenshot', '--mask=ignored', *display, work / (name + '.png')],
                       check=True)
        finally:
            if recording is not None:
                recording.send_signal(signal.SIGINT)
                if recording.wait(timeout=30):
                    raise RuntimeError('Recording failed')
        if process.wait():
            raise RuntimeError('StoreCapture failed. See the Xcode test result in target/store-capture.')


def encode(label, work, out):
    ffmpeg = [os.environ.get('FFMPEG', 'ffmpeg'), '-hide_banner', '-loglevel', 'error', '-n']
    out.mkdir(parents=True, exist_ok=True)
    names = ['Skyline', 'Prism', 'Orbit', 'Cover' if label == 'Duo' else 'Queue']
    for index, name in enumerate(names, 1):
        sp.run([*ffmpeg, '-i', work / (name + '.png'), '-frames:v', '1', '-pix_fmt', 'rgb24',
                out / f'{index:02d}-{name}.png'], check=True)
    scale = 'scale=' + DEVICES[label][1]
    if label == 'Duo':
        scale += (':force_original_aspect_ratio=decrease:force_divisible_by=2,'
                  'pad=1920:886:(ow-iw)/2:(oh-ih)/2:color=0x0b131e')
    sp.run([*ffmpeg, '-i', work / 'raw.mov', '-f', 'lavfi', '-i', 'anullsrc=cl=stereo:r=48000',
            '-map', '0:v:0', '-map', '1:a:0', '-vf', f'fps=30,{scale},setsar=1,format=yuv420p',
            '-t', '29.5', '-shortest', '-c:v', 'libx264', '-profile:v', 'high', '-level:v', '4.0',
            '-b:v', '11M', '-minrate', '11M', '-maxrate', '11M', '-bufsize', '15M',
            '-x264-params', 'nal-hrd=cbr:force-cfr=1', '-g', '60', '-preset', 'fast',
            '-c:a', 'aac', '-b:a', '256k', '-ar', '48000', '-ac', '2', '-map_metadata', '-1',
            '-movflags', '+faststart', out / (label + '-Preview.mp4')], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--device', choices=DEVICES)
    parser.add_argument('--runtime', default='com.apple.CoreSimulator.SimRuntime.iOS-27-3')
    args = parser.parse_args()
    os.chdir(ROOT)
    base = ROOT / 'dist'
    base.mkdir(exist_ok=True)
    dest = Path(tempfile.mkdtemp(prefix='StoreMedia-', dir=base))
    print('Saving to', dest, flush=True)
    for name in ([args.device] if args.device else DEVICES):
        model = 'com.apple.CoreSimulator.SimDeviceType.' + DEVICES[name][0]
        device = sp.check_output(sim('create', 'Store capture ' + name, model, args.runtime),
                                 text=True).strip()
        try:
            sp.run(sim('boot', device), check=True)
            sp.run(sim('bootstatus', device), check=True)
            sp.run(sim('status_bar', device, 'override', '--time', '9:41', '--dataNetwork', 'wifi',
                       '--wifiBars', '3', '--cellularBars', '4', '--batteryState', 'charged',
                       '--batteryLevel', '100'), check=True)
            with tempfile.TemporaryDirectory() as work:
                capture(device, name, Path(work))
                encode(name, Path(work), dest / name)
        finally:
            sp.run(sim('shutdown', device), check=False)
            sp.run(sim('delete', device), check=True)


if __name__ == '__main__':
    main()
