import type { RoomView } from '@thulla/shared-types';
import { playSound } from './sounds';

/** Pending round-end cat laugh; cleared when the socket shuts down. */
let catLaughTimer: ReturnType<typeof setTimeout> | null = null;

export function cancelRoundSounds(): void {
  if (catLaughTimer !== null) clearTimeout(catLaughTimer);
  catLaughTimer = null;
}

/** Everyone hears these: a player getting out plays 7 crore, the round's loser gets the cat laugh. */
export function playRoundSounds(prev: RoomView | null, next: RoomView): void {
  if (!prev || prev.code !== next.code || prev.round !== next.round || prev.status !== 'playing') return;
  const roundEnded = next.status !== 'playing';
  const loser = roundEnded ? next.lastRound?.bhabhiId : undefined;
  const wasOut = new Set(prev.players.filter((p) => p.out).map((p) => p.id));
  if (next.players.some((p) => p.out && !wasOut.has(p.id) && p.id !== loser)) playSound('sat-crore');
  if (loser) {
    cancelRoundSounds();
    catLaughTimer = setTimeout(() => {
      catLaughTimer = null;
      playSound('cat-laugh');
    }, 1500); // after 7 crore finishes
  }
}
