import type { Card, Suit } from '@thulla/shared-types';

const SUIT_ORDER: Record<Suit, number> = { S: 0, H: 1, D: 2, C: 3 };
const SUIT_SYMBOL: Record<Suit, string> = { S: '♠', H: '♥', D: '♦', C: '♣' };
const SUIT_NAME: Record<Suit, string> = { S: 'spades', H: 'hearts', D: 'diamonds', C: 'clubs' };

export function suitSymbol(suit: Suit): string {
  return SUIT_SYMBOL[suit];
}

export function suitName(suit: Suit): string {
  return SUIT_NAME[suit];
}

export function isRedSuit(suit: Suit): boolean {
  return suit === 'H' || suit === 'D';
}

export function rankLabel(rank: number): string {
  switch (rank) {
    case 14:
      return 'A';
    case 13:
      return 'K';
    case 12:
      return 'Q';
    case 11:
      return 'J';
    default:
      return String(rank);
  }
}

/** Suit order S,H,D,C, then rank ascending, then deck. */
export function compareCards(a: Card, b: Card): number {
  return SUIT_ORDER[a.suit] - SUIT_ORDER[b.suit] || a.rank - b.rank || a.deck - b.deck;
}

export function sortCards(cards: readonly Card[]): Card[] {
  return [...cards].sort(compareCards);
}

export function cardKey(c: Card): string {
  return `${c.suit}${c.rank}${c.deck}`;
}

export function sameCard(a: Card, b: Card): boolean {
  return a.suit === b.suit && a.rank === b.rank && a.deck === b.deck;
}

/**
 * SPEC 7: true when it is my turn, a trick is in progress (not leading, not the
 * first trick) and none of my legal cards follow the lead suit, i.e. any card I
 * play is a thulla.
 */
export function isAboutToThulla(args: {
  isMyTurn: boolean;
  leadSuit: Suit | null;
  isFirstTrick: boolean;
  legal: readonly Card[];
}): boolean {
  const { isMyTurn, leadSuit, isFirstTrick, legal } = args;
  if (!isMyTurn || isFirstTrick || leadSuit === null || legal.length === 0) return false;
  return !legal.some((c) => c.suit === leadSuit);
}

/** Export name in @letele/playing-cards, e.g. S10, Ha, Dk. */
export function deckKey(c: Pick<Card, 'suit' | 'rank'>): string {
  const r = c.rank > 10 ? rankLabel(c.rank).toLowerCase() : String(c.rank);
  return `${c.suit}${r}`;
}
