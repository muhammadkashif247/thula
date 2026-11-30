/** Positions are percentages of the table box. Seat 0 is the local player at the bottom, then clockwise. */
export interface Pt {
  x: number;
  y: number;
}

export function seatPoint(i: number, n: number): Pt {
  const a = Math.PI / 2 + (2 * Math.PI * i) / n;
  return { x: 50 + 43 * Math.cos(a), y: 50 + 42 * Math.sin(a) };
}

/** Where a seat's card rests in the middle of the table: a bit toward that seat. */
export function landPoint(i: number, n: number): Pt {
  const s = seatPoint(i, n);
  return { x: 50 + (s.x - 50) * 0.24, y: 50 + (s.y - 50) * 0.24 };
}

/** Stable messy-pile tilt per seat, -14..14 degrees. */
export function tilt(i: number): number {
  return ((i * 47) % 29) - 14;
}

export const WASTE: Pt = { x: 28, y: 50 };
