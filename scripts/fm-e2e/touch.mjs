// A finger on the houses of the map, as measure.mjs, measure-city.mjs and measure-phones.mjs share it.

/** The open houses on the screen with nothing of the interface over them: their key, their number on the map and where to touch them. */
export const openHouses = (page) => page.evaluate(() => {
  const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const out = [];
  for (const f of window.__field.all('houses')) {
    if (f.s) continue;
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    if (p.x > 40 && p.x < c.width - 40 && p.y > 140 && p.y < c.height - 140 && document.elementFromPoint(c.x + p.x, c.y + p.y) === m.getCanvas() && !out.some((o) => o.key === f.key)) out.push({ key: f.key, x: c.x + p.x, y: c.y + p.y });
  }
  return out;
});

/** Brings the camera close to the open house with the most open ones around it (the try-out Aktion marks at random from the clock). */
export const toOpenHouses = (page, zoom = 16.7) => page.evaluate((zoom) => {
  const m = window.__fmMap; const open = [];
  for (const source of ['houses', 'dots']) for (const f of window.__field.all(source)) {
    if (f.s) continue;
    const g = f.geometry; open.push(g.type === 'Point' ? g.coordinates : [(g.coordinates[0][0][0] + g.coordinates[0][2][0]) / 2, (g.coordinates[0][0][1] + g.coordinates[0][2][1]) / 2]);
  }
  // a house itself, not the middle of all of them: there may be none to touch there
  const near = (a) => open.filter((b) => Math.abs(a[0] - b[0]) < 0.0012 && Math.abs(a[1] - b[1]) < 0.0012).length;
  const some = open.filter((_, i) => i % Math.ceil(open.length / 200) === 0).map((at) => [near(at), at]);
  m.jumpTo({ zoom, center: some.length ? some.reduce((a, b) => (b[0] > a[0] ? b : a))[1] : m.getCenter() });
}, zoom);

/** A tap on the house and how long until the first frame that shows its new status, counted from the pointer's own time (waiting in the
 * queue of a busy page counts). The waiting asks the map for this one house only, so it costs next to nothing itself. */
export async function tapToColour(page, house) {
  await page.evaluate((key) => {
    window.__tap = null;
    const m = window.__fmMap;
    const at = { source: 'fm-field', sourceLayer: 'houses', id: window.__field.all('houses').find((f) => f.key === key).id };
    m.getCanvasContainer().addEventListener('pointerdown', (e) => {
      const look = () => {
        if (m.getFeatureState(at).s) requestAnimationFrame(() => { window.__tap = performance.now() - e.timeStamp; });
        else requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    }, { once: true, capture: true });
  }, house.key);
  await page.mouse.click(house.x, house.y);
  await page.waitForFunction(() => window.__tap !== null, null, { timeout: 20000 });
  return page.evaluate(() => window.__tap);
}
