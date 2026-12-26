// The houses and street pieces on the map, as the tests ask for them. They are drawn from tiles made on the device: a feature is known by a
// number, and its status is what the tile said when it was made, or what the map was told since.
//   await context.addInitScript(readField);   then in the page: __field.all('houses'), __field.state('houses', key)

/** `kind`: `houses` (outlines, from zoom 16 on), `dots` (further out) or `streets`. A key is the place in the Gebiet: the same on every device. */
export function readField() {
  const PER_GEBIET = 2 ** 20;
  const map = () => window.__fmMap;
  const all = (kind) => {
    if (!map()?.getSource('fm-field')) return [];
    const found = new Map();
    // (one that lies on the edge of two tiles is in both)
    for (const f of map().querySourceFeatures('fm-field', { sourceLayer: kind })) if (!found.has(f.id)) found.set(f.id, { key: f.id % PER_GEBIET, id: f.id, geometry: f.geometry, properties: f.properties });
    return [...found.values()];
  };
  const of = (kind, f) => {
    const told = map().getFeatureState({ source: 'fm-field', sourceLayer: kind, id: f.id });
    return { ...told, s: told.s ?? f.properties.s ?? 0 };
  };
  const near = (p, q) => Math.hypot((p[0] - q[0]) * 70000, (p[1] - q[1]) * 111000) < 1.5;
  const ends = (f) => [f.geometry.coordinates[0], f.geometry.coordinates.at(-1)];
  window.__field = {
    key: (id) => id % PER_GEBIET,
    all: (kind) => all(kind).map((f) => ({ key: f.key, id: f.id, geometry: f.geometry, ...of(kind, f) })),
    /** Status `s` and the flags `sel`, `hint`, `note`; nothing when it is not in the tiles on screen. */
    state: (kind, key) => { const f = all(kind).find((f) => f.key === key); return f ? of(kind, f) : {}; },
    /** The street between two crossings a piece (by its number on the map) is part of: on from both its ends while just one other goes on. */
    street: (id) => {
      const pieces = window.__field.all('streets'); const out = [pieces.find((f) => f.key === id % PER_GEBIET)];
      const open = ends(out[0]);
      while (open.length) {
        const at = open.pop(); const there = pieces.filter((f) => ends(f).some((p) => near(p, at)));
        const on = there.find((f) => !out.includes(f));
        if (there.length === 2 && on) { out.push(on); open.push(ends(on).find((p) => !near(p, at)) ?? at); }
      }
      return out;
    },
  };
}
