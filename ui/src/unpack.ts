// Where things go when modules are opened in place: the map keeps its shape,
// each opened module's functions take its spot, and what is close makes room.
// Functions with calls from or to other modules are on the circle's border.

import { moduleOf, type Positions, type Ring } from './model';

interface Opened {
  id: string;
  /** The functions to show. */
  members: string[];
}

/** A module's functions with links to other modules, and those without. */
interface Sides {
  border: string[];
  inside: string[];
}

interface Disc {
  x: number;
  y: number;
  /** 0 for a module that is not opened. */
  r: number;
}

/** Functions are this far apart, as a part of the map's longer side. */
const SPACING = 1 / 22;
const TIDY_ROUNDS = 80;
/** An angle that never repeats, to part things that are in one spot. */
const GOLDEN = Math.PI * (3 - Math.sqrt(5));

/** How many rings around each other hold `n` functions: 6 in the first, 12 in the next.
 *  Example: `ringsFor(7)` is 2. */
function ringsFor(n: number): number {
  let k = 0;
  while (3 * k * (k + 1) < n) k++;
  return k;
}

/** The smallest box around some positions.
 *  Example: one position at (1, 2) gives `{ x: [1, 1], y: [2, 2] }`. */
export function boxOf(at: Positions): { x: [number, number]; y: [number, number] } {
  const box: { x: [number, number]; y: [number, number] } = { x: [Infinity, -Infinity], y: [Infinity, -Infinity] };
  for (const p of at.values()) {
    box.x = [Math.min(box.x[0], p.x), Math.max(box.x[1], p.x)];
    box.y = [Math.min(box.y[0], p.y), Math.max(box.y[1], p.y)];
  }
  return at.size > 0 ? box : { x: [0, 1], y: [0, 1] };
}

/** `v`, moved so that a disc of radius `r` around it is within the range; its middle if it is too big. */
function within([low, high]: [number, number], v: number, r: number): number {
  return high - low < 2 * r ? (low + high) / 2 : Math.min(Math.max(v, low + r), high - r);
}

/** Moves modules out of the discs, and discs off each other. */
function makeRoom(discs: Map<string, Disc>, box: ReturnType<typeof boxOf>, gap: number): void {
  const all = [...discs.values()];
  const opened = all.filter((d) => d.r > 0);
  for (let round = 0; round < TIDY_ROUNDS; round++) {
    let moved = false;
    for (const a of opened) {
      all.forEach((b, i) => {
        // Two discs meet twice, once from each side.
        const need = a.r + b.r + gap;
        const far = Math.hypot(b.x - a.x, b.y - a.y);
        if (a === b || far >= need * 0.999) return;
        moved = true;
        const angle = far > 0 ? Math.atan2(b.y - a.y, b.x - a.x) : i * GOLDEN;
        const push = (d: Disc, by: number) => {
          d.x += Math.cos(angle) * by;
          d.y += Math.sin(angle) * by;
        };
        push(b, b.r > 0 ? (need - far) / 2 : need - far);
        if (b.r === 0) return;
        push(a, (far - need) / 2);
        for (const d of [a, b]) {
          d.x = within(box.x, d.x, d.r);
          d.y = within(box.y, d.y, d.r);
        }
      });
    }
    if (!moved) return;
  }
}

interface Spot {
  x: number;
  y: number;
}

/** Turns angles as little as it takes for them to be `least` apart, in a circle.
 *  Example: `spread([0, 0], 1)` is `[-0.5, 0.5]`. */
function spread(angles: number[], least: number): number[] {
  const order = angles.map((angle, i) => ({ angle, i })).sort((a, b) => a.angle - b.angle || a.i - b.i);
  const n = order.length;
  // A little less than all the room there is, so that this comes to rest.
  const gap = Math.min(least, (2 * Math.PI * 0.95) / n);
  for (let round = 0; round < 40 * n; round++) {
    let moved = false;
    order.forEach((a, k) => {
      const b = order[(k + 1) % n];
      if (!b || a === b) return;
      const short = gap - (b.angle + (k + 1 === n ? 2 * Math.PI : 0) - a.angle);
      if (short < 1e-3) return;
      moved = true;
      a.angle -= short / 2;
      b.angle += short / 2;
    });
    if (!moved) break;
  }
  const result = [...angles];
  for (const { angle, i } of order) result[i] = angle;
  return result;
}

/** The direction from `from` to the middle of `to`, or some direction if there is nothing there. */
function towards(from: Spot, to: Spot[], i: number): number {
  const dx = to.reduce((sum, p) => sum + p.x - from.x, 0);
  const dy = to.reduce((sum, p) => sum + p.y - from.y, 0);
  return to.length > 0 ? Math.atan2(dy, dx) : ((i * GOLDEN) % (2 * Math.PI)) - Math.PI;
}

/** Puts functions linked to other modules on the border, facing those, and
 *  the others on rings inside, near the ones they are linked to. */
function around(disc: Disc, { border, inside }: Sides, spotsOf: (id: string) => Spot[], step: number, at: Positions): void {
  const put = (id: string, angle: number, r: number) => at.set(id, { x: disc.x + Math.cos(angle) * r, y: disc.y + Math.sin(angle) * r });
  const facing = spread(
    border.map((id, i) => towards(disc, spotsOf(id), i)),
    step / disc.r,
  );
  border.forEach((id, i) => put(id, facing[i] ?? 0, disc.r));

  // Alone, it goes in the middle.
  if (inside.length === 1) return inside.forEach((id) => put(id, 0, 0));
  const queue = inside.map((id, i) => ({ id, angle: towards(disc, spotsOf(id), i) }));
  for (let k = ringsFor(inside.length); k > 0; k--) {
    const ring = queue.splice(0, 6 * k).sort((a, b) => a.angle - b.angle);
    const slot = (2 * Math.PI) / ring.length;
    // Turned so that the slots are as close as they can be to the angles asked for.
    const sum = (f: (v: number) => number) => ring.reduce((s, a, i) => s + f(a.angle - i * slot), 0);
    const turn = Math.atan2(sum(Math.sin), sum(Math.cos));
    ring.forEach(({ id }, i) => put(id, turn + i * slot, k * step));
  }
}

/** Opens modules on the map of modules at `base`. `links` are the lines to be
 *  drawn; the result depends on nothing else, so closing a module undoes it.
 *  Example: `unpack(base, [{ id: 'go:a', members: ['go:a/f'] }], [])` has
 *  `go:a/f` where `go:a` was, and one ring around it. */
export function unpack(base: Positions, opened: Opened[], links: [string, string][]): { at: Positions; rings: Omit<Ring, 'label'>[] } {
  if (opened.length === 0) return { at: base, rings: [] };
  const box = boxOf(base);
  const across = new Map<string, string[]>();
  const inner = new Map<string, string[]>();
  for (const [a, b] of links) {
    const kind = moduleOf(a) === moduleOf(b) ? inner : across;
    kind.set(a, [...(kind.get(a) ?? []), b]);
    kind.set(b, [...(kind.get(b) ?? []), a]);
  }
  const step = (Math.max(box.x[1] - box.x[0], box.y[1] - box.y[0]) || 1) * SPACING;
  // Functions on the border stick out.
  const gap = step;
  const discs = new Map<string, Disc>([...base].map(([id, p]) => [id, { ...p, r: 0 }]));
  const sides = new Map<string, Sides>();
  for (const { id, members } of opened) {
    const border = members.filter((m) => across.has(m));
    const inside = members.filter((m) => !across.has(m));
    sides.set(id, { border, inside });
    // Room for the rings inside, and all the way round for those on the border.
    const r = Math.max((ringsFor(inside.length) + 1) * step, (border.length * step * 1.1) / (2 * Math.PI), 1.5 * step);
    // One that is not among the modules shown starts at the edge.
    const spot = discs.get(id) ?? { x: box.x[1], y: (box.y[0] + box.y[1]) / 2 };
    const disc = { x: within(box.x, spot.x, r), y: within(box.y, spot.y, r), r };
    // Squeezed outwards rather than cut out, so that neighbours keep their order.
    for (const [other, d] of discs) {
      const far = Math.hypot(d.x - disc.x, d.y - disc.y);
      if (other === id || d.r > 0 || far === 0 || far >= 2 * (r + gap)) continue;
      const scale = (r + gap + far / 2) / far;
      d.x = disc.x + (d.x - disc.x) * scale;
      d.y = disc.y + (d.y - disc.y) * scale;
    }
    discs.set(id, disc);
  }
  makeRoom(discs, box, gap);

  const at: Positions = new Map([...discs].filter(([, d]) => d.r === 0).map(([id, { x, y }]) => [id, { x, y }]));
  const spots = (id: string) => {
    // A function on the border faces modules; one inside is near its own kind on the border.
    const module = (other: string) => discs.get(moduleOf(other));
    const to = across.get(id)?.map(module) ?? inner.get(id)?.map((other) => at.get(other)) ?? [];
    return to.filter((p) => p !== undefined);
  };
  const rings = opened.flatMap(({ id }) => {
    const [disc, side] = [discs.get(id), sides.get(id)];
    if (!disc || !side) return [];
    around(disc, side, spots, step, at);
    return [{ id, ...disc }];
  });
  return { at, rings };
}
