// Review these sets independently. The address check only concerns EU distribution.
export const dsa = 'AUT BEL BGR HRV CYP CZE DNK EST FIN FRA DEU GRC HUN IRL ITA LVA LTU LUX MLT NLD POL PRT ROU SVK SVN ESP SWE'.split(' ');
export const otherHolds = ['CHN'];
export const approved = `AFG AGO AIA ALB ARE ARG ARM ATG AUS AZE BEN BFA BHR BHS BIH BLR BLZ BMU BOL BRA BRB BRN BTN BWA
CAN CHE CHL CIV CMR COD COG COL CPV CRI CYM DMA DOM DZA ECU EGY FJI FSM GAB GBR GEO GHA GMB GNB GRD GTM GUY HKG HND
IDN IND IRQ ISL ISR JAM JOR JPN KAZ KEN KGZ KHM KNA KOR KWT LAO LBN LBR LBY LCA LKA MAC MAR MDA MDG MDV MEX MKD MLI
MMR MNE MNG MOZ MRT MSR MUS MWI MYS NAM NER NGA NIC NOR NPL NRU NZL OMN PAK PAN PER PHL PLW PNG PRY QAT RUS RWA SAU
SEN SGP SLB SLE SLV SRB STP SUR SWZ SYC TCA TCD THA TJK TKM TON TTO TUN TUR TWN TZA UGA UKR URY USA UZB VCT VEN VGB
VNM VUT XKS YEM ZAF ZMB ZWE`.split(/\s+/);

export const bundle = 'com.greymansoftware.kaleidiskscope';

export async function checkAvailability(get) {
  const apps = await get('/v1/apps?filter[bundleId]=' + bundle);
  if (apps.data.length !== 1 || apps.data[0].attributes.bundleId !== bundle)
    throw Error('Create the KaleiDiskScope iOS + macOS record in App Store Connect first.');
  const app = apps.data[0];
  const { data } = await get('/v1/apps/' + app.id + '/appAvailabilityV2');
  if (data.attributes.availableInNewTerritories !== false)
    throw Error('Disable automatic availability in new territories.');
  const page = await get('/v2/appAvailabilities/' + data.id + '/territoryAvailabilities?include=territory&limit=200');
  const expected = new Set([...approved, ...dsa, ...otherHolds]);
  if (page.links?.next || page.data.length !== expected.size)
    throw Error('Incomplete or changed Apple storefront list. Review the release policy.');
  const today = new Date().toISOString().slice(0, 10);
  // Apple retains historical dates even for disabled storefronts.
  const pending = date => date != null && (!/^\d{4}-\d{2}-\d{2}$/.test(date) || date > today);
  for (const row of page.data) {
    const code = row.relationships.territory.data.id;
    const a = row.attributes;
    const enable = approved.includes(code);
    if (!expected.delete(code) || a.available !== enable || a.preOrderEnabled !== false ||
        (!enable && (pending(a.releaseDate) || pending(a.preOrderPublishDate)))) {
      throw Error('Unexpected availability or preorder for ' + code);
    }
  }
  return app.id;
}
