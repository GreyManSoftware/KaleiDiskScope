import { test } from 'node:test';
import assert from 'node:assert/strict';
import { approved, dsa, otherHolds, bundle, checkAvailability } from './availability.mjs';

function example() {
  const settings = { availableInNewTerritories: false };
  const rows = [...approved, ...dsa, ...otherHolds].map(id => ({
    relationships: { territory: { data: { id } } },
    attributes: { available: approved.includes(id), preOrderEnabled: false }
  }));
  const pages = {
    ['/v1/apps?filter[bundleId]=' + bundle]: { data: [{ id: 'app', attributes: { bundleId: bundle } }] },
    '/v1/apps/app/appAvailabilityV2': { data: { id: 'policy', attributes: settings } },
    '/v2/appAvailabilities/policy/territoryAvailabilities?include=territory&limit=200': { data: rows }
  };
  return { settings, rows, check: () => checkAvailability(path => pages[path]) };
}

test('requires the reviewed 175 storefronts and the correct app', async () => {
  assert.equal(new Set([...approved, ...dsa, ...otherHolds]).size, 175);
  assert.equal(approved.length, 147);
  assert.equal(dsa.length, 27);
  assert.deepEqual(otherHolds, ['CHN']);
  const e = example();
  e.rows.at(-1).attributes.releaseDate = '2020-01-01';
  assert.equal(await e.check(), 'app');
  await assert.rejects(checkAvailability(() => ({data: []})), /Create/);
});

test('each excluded region blocks the release independently', async () => {
  for (const code of [...dsa, ...otherHolds]) {
    const { rows, check } = example();
    rows.find(row => row.relationships.territory.data.id === code).attributes.available = true;
    await assert.rejects(check(), new RegExp(code));
  }
});

test('reject partial, duplicate, future or ambiguous availability', async () => {
  for (const change of [
    e => e.rows.pop(),
    e => e.rows[1] = e.rows[2],
    e => e.settings.availableInNewTerritories = true,
    e => e.rows.at(-1).attributes.preOrderEnabled = true,
    e => e.rows.at(-1).attributes.releaseDate = '9999-01-01',
    e => e.rows.at(-1).attributes.available = null,
    e => e.rows[0].relationships.territory.data.id = 'ZZZ',
  ]) {
    const e = example();
    change(e);
    await assert.rejects(e.check());
  }
});
