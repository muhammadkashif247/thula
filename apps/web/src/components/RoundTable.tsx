import { useEffect, useMemo, useState } from 'react';
import type { PlayerView, RoomView, TrickPlay } from '@thulla/shared-types';
import { suitSymbol } from '../lib/cards';
import { getSounds } from '../lib/sounds';
import { landPoint, seatPoint, tilt, WASTE, type Pt } from '../lib/seats';
import { useSweep } from '../hooks/useSweep';
import { useNow } from '../hooks/useNow';
import { useStore } from '../store';
import FlyCard from './FlyCard';
import { CardBack } from './PlayingCard';
import Seat, { type SeatNote } from './Seat';

const BUBBLE_MS = 4000;
const REACTION_MS = 2500;

/** Newest item per player that is younger than maxAge. `items` is in receipt order. */
function freshByPlayer<T extends { playerId: string }>(
  items: T[],
  timeOf: (t: T) => number,
  now: number,
  maxAge: number,
  keep: (t: T) => boolean = () => true,
): Map<string, T> {
  const out = new Map<string, T>();
  for (let i = items.length - 1; i >= 0; i--) {
    const item = items[i];
    if (now - timeOf(item) >= maxAge) break;
    if (keep(item) && !out.has(item.playerId)) out.set(item.playerId, item);
  }
  return out;
}

/** Plays in from its seat to the middle of the table. */
function LiveCard({ play, from, to, rot }: { play: TrickPlay; from: Pt; to: Pt; rot: number }) {
  const [landed, setLanded] = useState(false);
  useEffect(() => {
    const id = requestAnimationFrame(() => requestAnimationFrame(() => setLanded(true)));
    return () => cancelAnimationFrame(id);
  }, []);
  return (
    <FlyCard testId="trick-card" card={play.card} at={landed ? to : from} rot={landed ? rot : 0} scale={landed ? 1 : 0.6} opacity={landed ? 1 : 0.5} />
  );
}

export default function RoundTable({ room }: { room: RoomView }) {
  const lastTrick = useStore((s) => s.lastTrick);
  const eventSeq = useStore((s) => s.eventSeq);
  const sweep = useSweep(lastTrick, eventSeq);
  const chat = useStore((s) => s.chat);
  const reactions = useStore((s) => s.reactions);
  // Labels last a few seconds; the clock ticks only once there is something to age out.
  const now = useNow(250, chat.length > 0 || reactions.length > 0);
  const notes = useMemo(() => {
    const bubble = freshByPlayer(chat, (m) => m.receivedAt, now, BUBBLE_MS);
    const emoji = freshByPlayer(reactions, (r) => r.at, now, REACTION_MS, (r) => r.kind === 'emoji');
    const sound = freshByPlayer(reactions, (r) => r.at, now, REACTION_MS, (r) => r.kind === 'sound');
    const labelOf = (id: string) => getSounds().find((s) => s.id === id)?.label ?? id;
    return (id: string) => ({
      bubble: bubble.has(id) ? { text: bubble.get(id)!.text, at: bubble.get(id)!.receivedAt } : undefined,
      emoji: emoji.has(id) ? { text: emoji.get(id)!.text, at: emoji.get(id)!.at } : undefined,
      sound: sound.has(id) ? { text: labelOf(sound.get(id)!.text), at: sound.get(id)!.at } : undefined,
    } satisfies { bubble?: SeatNote; emoji?: SeatNote; sound?: SeatNote });
  }, [chat, reactions, now]);

  const n = room.players.length;
  const mySeat = room.players.find((p) => p.id === room.you)?.seat ?? 0;
  // Local player first, then clockwise by seat.
  const ordered = useMemo(
    () => [...room.players].sort((a, b) => ((a.seat - mySeat + n) % n) - ((b.seat - mySeat + n) % n)),
    [room.players, mySeat, n],
  );
  const idx = (id: string) => Math.max(0, ordered.findIndex((p: PlayerView) => p.id === id));
  const hitId = sweep?.event.kind === 'thulla' && sweep.phase === 'out' ? sweep.event.winner : null;

  return (
    <div data-testid="trick-area" className="relative mx-auto aspect-[11/10] w-full max-w-md select-none">
      {/* wooden rail + felt */}
      <div className="absolute inset-x-[7%] inset-y-[10%] rounded-[50%] bg-gradient-to-b from-amber-800 to-amber-950 p-[2.2%] shadow-2xl shadow-black/60">
        <div className="h-full w-full rounded-[50%] bg-[radial-gradient(ellipse_at_center,#1f7a45_0%,#14532d_60%,#0d3a20_100%)] shadow-[inset_0_6px_30px_rgba(0,0,0,.55)]" />
      </div>

      <div className="pointer-events-none absolute left-1/2 top-[30%] z-0 -translate-x-1/2 text-xs text-emerald-100/70">
        {room.leadSuit ? `Lead ${suitSymbol(room.leadSuit)}` : room.trick.length === 0 && (room.isFirstTrick ? 'Opening trick' : 'New trick')}
      </div>

      {room.wasteCount > 0 && (
        <div className="absolute z-0 -translate-x-1/2 -translate-y-1/2" style={{ left: `${WASTE.x}%`, top: `${WASTE.y}%` }}>
          <div className="relative">
            <CardBack size="sm" className="absolute -left-0.5 -top-0.5 rotate-[-6deg]" />
            <CardBack size="sm" className="relative rotate-3" />
            <span className="absolute -bottom-2 left-1/2 -translate-x-1/2 rounded-full bg-black/60 px-1.5 text-[10px] tabular-nums">
              {room.wasteCount}
            </span>
          </div>
        </div>
      )}

      {ordered.map((p, i) => (
        <Seat
          key={p.id}
          player={p}
          at={seatPoint(i, n)}
          isMe={p.id === room.you}
          isTurn={room.turnPlayerId === p.id}
          hit={hitId === p.id}
          {...notes(p.id)}
        />
      ))}

      {room.trick.map((t) => {
        const i = idx(t.playerId);
        return <LiveCard key={`${t.playerId}-${t.card.suit}${t.card.rank}${t.card.deck}`} play={t} from={seatPoint(i, n)} to={landPoint(i, n)} rot={tilt(i)} />;
      })}

      {sweep &&
        sweep.event.cards.map((t, k, all) => {
          const i = idx(t.playerId);
          const dest = sweep.event.kind === 'thulla' ? seatPoint(idx(sweep.event.winner), n) : WASTE;
          const arriving = k === all.length - 1 && sweep.phase === 'in';
          const out = sweep.phase === 'out';
          return (
            <FlyCard
              key={`s-${t.playerId}-${t.card.suit}${t.card.rank}${t.card.deck}`}
              card={t.card}
              at={arriving ? seatPoint(i, n) : out ? dest : landPoint(i, n)}
              rot={arriving ? 0 : tilt(i)}
              scale={arriving ? 0.6 : out ? 0.5 : 1}
              opacity={arriving ? 0.5 : out ? 0 : 1}
              delay={out ? k * 40 : 0}
            />
          );
        })}
    </div>
  );
}
