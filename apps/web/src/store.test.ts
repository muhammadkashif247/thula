import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useStore } from './store';

describe('reactions', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(1_000_000);
    useStore.getState().reset();
  });
  afterEach(() => vi.useRealTimers());

  it('stores emoji and sound reactions with client receipt time', () => {
    const { applyServerMessage } = useStore.getState();
    applyServerMessage({ type: 'emoji', payload: { playerId: 'a', emoji: '🔥' } });
    vi.setSystemTime(1_000_500);
    applyServerMessage({ type: 'sound:played', payload: { playerId: 'b', soundId: 'cat-laugh' } });
    expect(useStore.getState().reactions).toEqual([
      { playerId: 'a', text: '🔥', kind: 'emoji', at: 1_000_000 },
      { playerId: 'b', text: 'cat-laugh', kind: 'sound', at: 1_000_500 },
    ]);
  });

  it('keeps only the last 30 reactions', () => {
    for (let i = 0; i < 35; i++) {
      useStore.getState().applyServerMessage({ type: 'emoji', payload: { playerId: `p${i}`, emoji: '😂' } });
    }
    const list = useStore.getState().reactions;
    expect(list).toHaveLength(30);
    expect(list[0].playerId).toBe('p5');
    expect(list[29].playerId).toBe('p34');
  });

  it('stamps chat lines with client receipt time and clears on reset', () => {
    useStore.getState().applyServerMessage({ type: 'chat:message', payload: { playerId: 'a', text: 'hi', at: 42 } });
    expect(useStore.getState().chat[0]).toEqual({ playerId: 'a', text: 'hi', at: 42, receivedAt: 1_000_000 });
    useStore.getState().reset();
    expect(useStore.getState().reactions).toEqual([]);
    expect(useStore.getState().chat).toEqual([]);
  });
});
