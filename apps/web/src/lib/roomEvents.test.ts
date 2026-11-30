import { describe, expect, it } from 'vitest';
import type { PlayerView } from '@thulla/shared-types';
import { diffRoomEvents } from './roomEvents';

const p = (id: string, extra: Partial<PlayerView> = {}): PlayerView => ({
  id,
  name: id.toUpperCase(),
  seat: 0,
  connected: true,
  cardCount: 0,
  out: false,
  totalPenalty: 0,
  left: false,
  ...extra,
});

const base = { prevHostId: 'a', nextHostId: 'a', me: 'me' };

describe('diffRoomEvents', () => {
  it('reports a new player as joined', () => {
    expect(diffRoomEvents({ ...base, prevPlayers: [p('a')], nextPlayers: [p('a'), p('b')] })).toEqual(['B joined']);
  });

  it('reports a removed seat or a left flag as left', () => {
    expect(diffRoomEvents({ ...base, prevPlayers: [p('a'), p('b')], nextPlayers: [p('a')] })).toEqual(['B left']);
    expect(
      diffRoomEvents({ ...base, prevPlayers: [p('a'), p('b')], nextPlayers: [p('a'), p('b', { left: true, connected: false })] }),
    ).toEqual(['B left']);
  });

  it('reports connection flips but ignores left players', () => {
    expect(diffRoomEvents({ ...base, prevPlayers: [p('a'), p('b')], nextPlayers: [p('a'), p('b', { connected: false })] })).toEqual([
      'B disconnected',
    ]);
    expect(
      diffRoomEvents({
        ...base,
        prevPlayers: [p('a'), p('b', { connected: false })],
        nextPlayers: [p('a'), p('b')],
      }),
    ).toEqual(['B reconnected']);
    expect(
      diffRoomEvents({
        ...base,
        prevPlayers: [p('a'), p('b', { left: true, connected: true })],
        nextPlayers: [p('a'), p('b', { left: true, connected: false })],
      }),
    ).toEqual([]); // already left: no repeat toast;
  });

  it('does not repeat left for a seat that already left and is then removed', () => {
    expect(
      diffRoomEvents({
        ...base,
        prevPlayers: [p('a'), p('b', { left: true, connected: false })],
        nextPlayers: [p('a')],
      }),
    ).toEqual([]);
  });

  it('reports a host change', () => {
    expect(diffRoomEvents({ ...base, nextHostId: 'b', prevPlayers: [p('a'), p('b')], nextPlayers: [p('a'), p('b')] })).toEqual([
      'B is now host',
    ]);
  });

  it('never reports about me', () => {
    expect(
      diffRoomEvents({
        prevHostId: 'a',
        nextHostId: 'me',
        me: 'me',
        prevPlayers: [p('a'), p('me', { connected: false })],
        nextPlayers: [p('a')],
      }),
    ).toEqual([]);
    expect(diffRoomEvents({ ...base, prevPlayers: [p('a')], nextPlayers: [p('a'), p('me')] })).toEqual([]);
  });

  it('returns nothing when nothing changed', () => {
    expect(diffRoomEvents({ ...base, prevPlayers: [p('a')], nextPlayers: [p('a')] })).toEqual([]);
  });
});
