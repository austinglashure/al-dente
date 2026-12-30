// Where things go when modules are opened in place: the map keeps its shape,
// each opened module's functions take its spot, and what is close makes room.

import { moduleOf, type Positions, type Ring } from './model';

interface Opened {
  id: string;
  /** The functions to show. */
  members: string[];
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
  let k = 1;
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

/** Puts functions on rings around their module's spot, each on the side of what it is linked to. */
function around(disc: Disc, members: string[], linked: Map<string, { x: number; y: number }[]>, step: number, at: Positions): void {
  const angles = members.map((id, i) => {
    const to = linked.get(id) ?? [];
    const dx = to.reduce((sum, p) => sum + p.x - disc.x, 0);
    const dy = to.reduce((sum, p) => sum + p.y - disc.y, 0);
    return { id, angle: to.length > 0 ? Math.atan2(dy, dx) : (i * GOLDEN) % Math.PI, out: to.length > 0 };
  });
  // Those linked to other modules go on the outside.
  const queue = [...angles.filter((a) => a.out), ...angles.filter((a) => !a.out)];
  for (let k = ringsFor(members.length); k > 0; k--) {
    const ring = queue.splice(0, 6 * k).sort((a, b) => a.angle - b.angle);
    const slot = (2 * Math.PI) / ring.length;
    // Turned so that the slots are as close as they can be to the angles asked for.
    const sum = (f: (v: number) => number) => ring.reduce((s, a, i) => s + f(a.angle - i * slot), 0);
    const turn = Math.atan2(sum(Math.sin), sum(Math.cos));
    ring.forEach(({ id }, i) => {
      const angle = turn + i * slot;
      at.set(id, { x: disc.x + Math.cos(angle) * k * step, y: disc.y + Math.sin(angle) * k * step });
    });
  }
}

/** Opens modules on the map of modules at `base`. `links` are the lines to be
 *  drawn; the result depends on nothing else, so closing a module undoes it.
 *  Example: `unpack(base, [{ id: 'go:a', members: ['go:a/f'] }], [])` has
 *  `go:a/f` where `go:a` was, and one ring around it. */
export function unpack(base: Positions, opened: Opened[], links: [string, string][]): { at: Positions; rings: Omit<Ring, 'label'>[] } {
  if (opened.length === 0) return { at: base, rings: [] };
  const box = boxOf(base);
  const step = (Math.max(box.x[1] - box.x[0], box.y[1] - box.y[0]) || 1) * SPACING;
  const gap = step / 2;
  const discs = new Map<string, Disc>([...base].map(([id, p]) => [id, { ...p, r: 0 }]));
  for (const { id, members } of opened) {
    const r = (ringsFor(members.length) + 0.6) * step;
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

  const linked = new Map<string, { x: number; y: number }[]>();
  const link = (from: string, to: string) => {
    const end = discs.get(moduleOf(to));
    if (end && moduleOf(from) !== moduleOf(to)) linked.set(from, [...(linked.get(from) ?? []), end]);
  };
  for (const [a, b] of links) {
    link(a, b);
    link(b, a);
  }
  const at: Positions = new Map([...discs].filter(([, d]) => d.r === 0).map(([id, { x, y }]) => [id, { x, y }]));
  const rings = opened.flatMap(({ id, members }) => {
    const disc = discs.get(id);
    if (!disc) return [];
    around(disc, members, linked, step, at);
    return [{ id, ...disc }];
  });
  return { at, rings };
}
