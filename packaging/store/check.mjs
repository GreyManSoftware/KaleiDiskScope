// Read-only. Review both the Apple drafts and the storefront policy before release.
import { readFileSync } from 'node:fs';
import { get } from '../apple.mjs';
import { checkAvailability } from '../availability.mjs';

const copy = JSON.parse(readFileSync(new URL('./en-GB.json', import.meta.url)));
const version = readFileSync('ios/Configuration.xcconfig', 'utf8').match(/^MARKETING_VERSION = (.+)$/m)[1];
const devices = {
  IOS: ['IPHONE_61', 'IPHONE_67', 'IPHONE_DUO', 'IPAD_PRO_3GEN_129'],
  MAC_OS: ['DESKTOP']
};

async function children(row, relationship) {
  const page = await get('/v1/' + row.type + '/' + row.id + '/' + relationship);
  if (page.links?.next) throw Error('Unexpected pagination for ' + relationship);
  return page.data;
}

async function checkMedia(loc, platform, preview) {
  const kind = preview ? 'appPreview' : 'appScreenshot';
  const field = preview ? 'previewType' : 'screenshotDisplayType';
  const sets = await children(loc, kind + 'Sets');
  for (const device of devices[platform]) {
    const code = preview ? device : 'APP_' + device;
    const set = sets.find(row => row.attributes[field] === code);
    if (!set) throw Error('Missing ' + kind + ' set for ' + device);
    const assets = await children(set, kind + 's');
    const minimum = preview ? 1 : platform === 'IOS' ? 4 : 3;
    if (assets.length < minimum) throw Error('Missing ' + kind + ' for ' + device);
    for (const { attributes: asset } of assets) {
      const state = asset.assetDeliveryState?.state;
      if (state !== 'COMPLETE') throw Error(device + ' ' + asset.fileName + ' ' + state);
    }
    console.log(device, assets.map(a => a.attributes.fileName).join(', '));
  }
}

const app = { type: 'apps', id: await checkAvailability(get) };
const versions = await children(app, 'appStoreVersions');
for (const platform of Object.keys(devices)) {
  const row = versions.find(({ attributes: a }) => a.platform === platform && a.versionString === version);
  if (row?.attributes.releaseType !== 'MANUAL') throw Error('Check manual release for ' + platform);
  const loc = (await children(row, 'appStoreVersionLocalizations')).find(l => l.attributes.locale === 'en-GB');
  for (const field of ['description', 'keywords']) {
    if (loc?.attributes[field] !== copy[platform][field]) throw Error('Check ' + platform + ' ' + field);
  }
  await Promise.all([checkMedia(loc, platform, true), checkMedia(loc, platform, false)]);
}
