import type { PlayerView } from '@thulla/shared-types';

export interface RoomDiff {
  prevPlayers: PlayerView[];
  nextPlayers: PlayerView[];
  prevHostId: string;
  nextHostId: string;
  /** the viewing player's id; no toast is ever shown about yourself */
  me: string;
}

/** Turns two consecutive player lists into toast lines. Pure: no store or DOM access. */
export function diffRoomEvents({ prevPlayers, nextPlayers, prevHostId, nextHostId, me }: RoomDiff): string[] {
  const prev = new Map(prevPlayers.map((p) => [p.id, p]));
  const next = new Map(nextPlayers.map((p) => [p.id, p]));
  const out: string[] = [];

  for (const p of nextPlayers) {
    if (p.id === me || p.left) continue;
    const before = prev.get(p.id);
    if (!before) out.push(`${p.name} joined`);
    else if (!before.left && before.connected && !p.connected) out.push(`${p.name} disconnected`);
    else if (!before.left && !before.connected && p.connected) out.push(`${p.name} reconnected`);
  }

  for (const p of prevPlayers) {
    if (p.id === me) continue;
    const after = next.get(p.id);
    if (!p.left && (!after || after.left)) out.push(`${p.name} left`);
  }

  if (prevHostId !== nextHostId && nextHostId !== me) {
    const host = next.get(nextHostId);
    if (host && !host.left) out.push(`${host.name} is now host`);
  }

  return out;
}
