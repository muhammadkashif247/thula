import { describe, expect, it } from 'vitest';
import type { Card } from '@thulla/shared-types';
import { isAboutToThulla, rankLabel, sortCards } from './cards';

const c = (suit: Card['suit'], rank: number, deck = 0): Card => ({ suit, rank, deck });

describe('sortCards', () => {
  it('orders by suit S,H,D,C then rank then deck', () => {
    const hand = [c('C', 2), c('S', 14), c('H', 3), c('S', 2, 1), c('S', 2, 0), c('D', 10)];
    expect(sortCards(hand)).toEqual([
      c('S', 2, 0),
      c('S', 2, 1),
      c('S', 14),
      c('H', 3),
      c('D', 10),
      c('C', 2),
    ]);
  });

  it('does not mutate its input', () => {
    const hand = [c('C', 2), c('S', 3)];
    sortCards(hand);
    expect(hand[0]).toEqual(c('C', 2));
  });
});

describe('isAboutToThulla', () => {
  const base = { isMyTurn: true, leadSuit: 'H' as const, isFirstTrick: false };

  it('is true when no legal card follows the lead suit', () => {
    expect(isAboutToThulla({ ...base, legal: [c('S', 9), c('C', 3)] })).toBe(true);
  });

  it('is false when a legal card follows the lead suit', () => {
    expect(isAboutToThulla({ ...base, legal: [c('H', 9)] })).toBe(false);
  });

  it('is false when it is not my turn', () => {
    expect(isAboutToThulla({ ...base, isMyTurn: false, legal: [c('S', 9)] })).toBe(false);
  });

  it('is false on the first trick', () => {
    expect(isAboutToThulla({ ...base, isFirstTrick: true, legal: [c('S', 9)] })).toBe(false);
  });

  it('is false when I am leading (no lead suit yet)', () => {
    expect(isAboutToThulla({ ...base, leadSuit: null, legal: [c('S', 9)] })).toBe(false);
  });

  it('is false when there are no legal cards', () => {
    expect(isAboutToThulla({ ...base, legal: [] })).toBe(false);
  });
});

describe('rankLabel', () => {
  it('maps face ranks and numbers', () => {
    expect([14, 13, 12, 11, 10, 2].map(rankLabel)).toEqual(['A', 'K', 'Q', 'J', '10', '2']);
  });
});
