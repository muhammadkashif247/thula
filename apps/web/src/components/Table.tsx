import { useEffect, useMemo, useState } from 'react';
import type { Card, PlayerView, RoomView } from '@thulla/shared-types';
import { cardKey, isAboutToThulla, rankLabel, sameCard, suitSymbol } from '../lib/cards';
import { sendMessage } from '../lib/socket';
import { useNow } from '../hooks/useNow';
import type { ThullaEvent } from '../store';
import PlayingCard from './PlayingCard';
import SoundBar from './SoundBar';
import ThullaBanner from './ThullaBanner';
import { Badge, Button, panel } from './ui';

interface Props {
  room: RoomView;
  hand: Card[];
  legal: Card[];
  thullaEvent: ThullaEvent | null;
}

export default function Table({ room, hand, legal, thullaEvent }: Props) {
  const me = room.you;
  const players = room.players;
  const n = players.length;
  const myPlayer = players.find((p) => p.id === me);
  const mySeat = myPlayer?.seat ?? 0;

  // Opponents ordered clockwise from me.
  const opponents = useMemo(
    () =>
      players
        .filter((p) => p.id !== me)
        .sort((a, b) => ((a.seat - mySeat + n) % n) - ((b.seat - mySeat + n) % n)),
    [players, me, mySeat, n],
  );

  const nameOf = (id: string) => players.find((p) => p.id === id)?.name ?? id;
  const isMyTurn = room.turnPlayerId === me;
  const turnName = room.turnPlayerId ? nameOf(room.turnPlayerId) : null;

  const now = useNow(250, room.turnDeadline !== null);
  const secondsLeft =
    room.turnDeadline !== null ? Math.max(0, Math.ceil((room.turnDeadline - now) / 1000)) : null;

  const [selected, setSelected] = useState<Card | null>(null);
  const [soundId, setSoundId] = useState<string | null>(null);

  // A selection made on my turn must not carry over to someone else's turn.
  useEffect(() => {
    if (!isMyTurn) {
      setSelected(null);
      setSoundId(null);
    }
  }, [isMyTurn]);

  const isLegal = (c: Card) => legal.some((l) => sameCard(l, c));
  const selectedValid = isMyTurn && selected && isLegal(selected) ? selected : null;
  const aboutToThulla = isAboutToThulla({
    isMyTurn,
    leadSuit: room.leadSuit,
    isFirstTrick: room.isFirstTrick,
    legal,
  });
  const handSize = hand.length > 12 ? 'sm' : 'md';

  const play = (card: Card) => {
    sendMessage({
      type: 'game:play',
      payload: aboutToThulla && soundId ? { card, soundId } : { card },
    });
    setSelected(null);
    setSoundId(null);
  };

  const tapCard = (card: Card) => {
    if (!isLegal(card)) return;
    if (selectedValid && sameCard(selectedValid, card)) play(card);
    else setSelected(card);
  };

  const turnLabel = isMyTurn ? 'Your turn' : turnName ? `${turnName}'s turn` : 'Waiting…';
  const leadHint = room.leadSuit ? `Lead ${suitSymbol(room.leadSuit)}` : 'You may lead';

  return (
    <div className={`flex flex-1 flex-col gap-3 ${myPlayer?.out ? '' : 'pb-[calc(5rem+env(safe-area-inset-bottom))]'}`}>
      <ThullaBanner event={thullaEvent} nameOf={nameOf} />

      <div className="flex items-center justify-between text-xs text-emerald-200/80">
        <span>
          Round {room.round}
          {room.isFirstTrick && <span className="ml-2 text-amber-200">First trick: everyone plays</span>}
        </span>
        <span>Waste {room.wasteCount}</span>
      </div>

      {opponents.length > 5 ? (
        <div className="-mx-4 flex gap-1.5 overflow-x-auto px-4 pb-1" data-testid="opponents-row">
          {opponents.map((p) => (
            <OpponentChip key={p.id} player={p} isTurn={room.turnPlayerId === p.id} />
          ))}
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-2 min-[400px]:grid-cols-3">
          {opponents.map((p) => (
            <OpponentSeat key={p.id} player={p} isTurn={room.turnPlayerId === p.id} />
          ))}
        </div>
      )}

      <div data-testid="trick-area" className="relative flex min-h-[10rem] flex-1 flex-col items-center justify-center rounded-3xl bg-felt-900/70 p-3 ring-1 ring-white/5">
        <span className="absolute left-3 top-2 text-xs text-emerald-200/70">{leadHint}</span>
        {room.trick.length === 0 ? (
          <p className="text-sm text-emerald-200/50">{room.isFirstTrick ? 'Opening trick' : 'Table is empty'}</p>
        ) : (
          <div className="flex flex-wrap items-end justify-center gap-2">
            {room.trick.map((t) => (
              <div key={t.playerId} className="flex flex-col items-center gap-1">
                <PlayingCard card={t.card} size="sm" />
                <span className="max-w-[4.5rem] truncate text-[11px] text-emerald-100/80">{nameOf(t.playerId)}</span>
              </div>
            ))}
          </div>
        )}
      </div>

      <div
        data-testid="turn-label"
        className={`flex items-center justify-between rounded-xl px-3 py-2 text-sm ${
          isMyTurn ? 'bg-amber-400 font-semibold text-felt-950' : 'bg-black/25'
        }`}
      >
        <span>{turnLabel}</span>
        <span className="flex items-center gap-2">
          {isMyTurn && !aboutToThulla && <span className="text-xs">{leadHint}</span>}
          {secondsLeft !== null && room.turnPlayerId && <span className="tabular-nums">{secondsLeft}s</span>}
        </span>
      </div>

      {myPlayer?.out ? (
        <div className={`${panel} text-center text-sm text-emerald-100`}>
          You got away! Watching the rest of the round.
        </div>
      ) : (
        <>
          {aboutToThulla && (
            <SoundBar value={soundId} onChange={setSoundId} adultAllowed={room.settings.adultSounds} />
          )}

          <div className="flex flex-wrap justify-center gap-1.5 pt-1">
            {hand.map((c) => (
              <PlayingCard
                key={cardKey(c)}
                card={c}
                size={handSize}
                testId="hand-card"
                selected={!!selectedValid && sameCard(selectedValid, c)}
                disabled={!isLegal(c)}
                onClick={() => tapCard(c)}
              />
            ))}
          </div>

          {/* Fixed bar; the page reserves matching bottom padding so the hand is never hidden under it. */}
          <div className="fixed inset-x-0 bottom-0 z-30 bg-felt-950/90 pb-[max(0.5rem,env(safe-area-inset-bottom))] backdrop-blur">
            <div className="mx-auto flex h-16 w-full max-w-md items-center justify-between gap-3 px-4">
              <span className="min-w-0 truncate text-sm text-emerald-100/90">
                {selectedValid
                  ? `Selected ${rankLabel(selectedValid.rank)}${suitSymbol(selectedValid.suit)}`
                  : isMyTurn
                    ? 'Tap a card, then Play'
                    : `${hand.length} cards`}
              </span>
              <Button
                variant="primary"
                disabled={!selectedValid}
                data-testid="play-button"
                onClick={() => selectedValid && play(selectedValid)}
              >
                Play
              </Button>
            </div>
          </div>
        </>
      )}
    </div>
  );
}

function OpponentChip({ player, isTurn }: { player: PlayerView; isTurn: boolean }) {
  return (
    <div
      className={`flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-xs ring-1 ${
        isTurn ? 'bg-amber-400/15 ring-amber-400' : 'bg-black/25 ring-white/10'
      } ${player.out ? 'opacity-60' : ''}`}
    >
      <span
        className={`h-2 w-2 shrink-0 rounded-full ${player.connected ? 'bg-emerald-400' : 'bg-slate-500'}`}
        title={player.connected ? 'Connected' : 'Disconnected'}
      />
      <span className="max-w-[6rem] truncate font-semibold">{player.name}</span>
      {player.out ? <Badge>Out</Badge> : <span className="text-emerald-100/80">{player.cardCount}</span>}
    </div>
  );
}

function OpponentSeat({ player, isTurn }: { player: PlayerView; isTurn: boolean }) {
  return (
    <div
      className={`rounded-xl p-2 ring-1 transition ${
        isTurn ? 'bg-amber-400/10 ring-amber-400' : 'bg-black/20 ring-white/10'
      } ${player.out ? 'opacity-60' : ''}`}
    >
      <div className="flex items-center gap-1.5">
        <span
          className={`h-2 w-2 shrink-0 rounded-full ${player.connected ? 'bg-emerald-400' : 'bg-slate-500'}`}
          title={player.connected ? 'Connected' : 'Disconnected'}
        />
        <span className="truncate text-sm font-semibold">{player.name}</span>
      </div>
      <div className="mt-1 flex items-center justify-between text-xs text-emerald-100/80">
        {player.out ? <Badge>Out</Badge> : <span>{player.cardCount} cards</span>}
        <span>pen. {player.totalPenalty}</span>
      </div>
    </div>
  );
}
