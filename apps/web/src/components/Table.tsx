import { useEffect, useState } from 'react';
import type { Card, RoomView } from '@thulla/shared-types';
import { cardKey, isAboutToThulla, rankLabel, sameCard, suitSymbol } from '../lib/cards';
import { sendMessage } from '../lib/socket';
import { getMySound, getSounds, setMySound, visibleSounds } from '../lib/sounds';
import { useNow } from '../hooks/useNow';
import type { ThullaEvent } from '../store';
import PlayingCard from './PlayingCard';
import SoundBar from './SoundBar';
import ThullaBanner from './ThullaBanner';
import RoundTable from './RoundTable';
import TakePrompt from './TakePrompt';
import TakeButton from './TakeButton';
import { Button, panel } from './ui';

interface Props {
  room: RoomView;
  hand: Card[];
  legal: Card[];
  thullaEvent: ThullaEvent | null;
}

export default function Table({ room, hand, legal, thullaEvent }: Props) {
  const me = room.you;
  const players = room.players;
  const myPlayer = players.find((p) => p.id === me);

  const nameOf = (id: string) => players.find((p) => p.id === id)?.name ?? id;
  const isMyTurn = room.turnPlayerId === me;
  const turnName = room.turnPlayerId ? nameOf(room.turnPlayerId) : null;

  const now = useNow(250, room.turnDeadline !== null);
  const secondsLeft =
    room.turnDeadline !== null ? Math.max(0, Math.ceil((room.turnDeadline - now) / 1000)) : null;

  const [selected, setSelected] = useState<Card | null>(null);
  const [savedId, setSoundIdState] = useState<string | null>(getMySound);
  // A saved sound the table can no longer use (e.g. an adult clip while adult sounds are off) counts as no sound.
  const playable = new Set(visibleSounds(getSounds(), room.settings.adultSounds).map((s) => s.id));
  const soundId = savedId !== null && playable.has(savedId) ? savedId : null;

  // The chosen sound is remembered on this device and reused for every thulla.
  const setSoundId = (id: string | null) => {
    setMySound(id);
    setSoundIdState(id);
  };

  // A selection made on my turn must not carry over to someone else's turn.
  useEffect(() => {
    if (!isMyTurn) {
      setSelected(null);
      setSoundIdState(getMySound());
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
    setSoundIdState(getMySound());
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
      <TakePrompt room={room} />

      <div className="flex items-center justify-between text-xs text-emerald-200/80">
        <span>
          Round {room.round}
          {room.isFirstTrick && <span className="ml-2 text-amber-200">First trick: everyone plays</span>}
        </span>
      </div>

      <RoundTable room={room} />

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

          {room.takeRequest?.from === me && (
            <p className="text-center text-xs text-amber-200">Waiting for {nameOf(room.takeRequest.to)} to answer…</p>
          )}
          {isMyTurn && !room.isFirstTrick && !room.takeRequest && (
            <TakeButton targetName={room.canTakeFrom ? nameOf(room.canTakeFrom) : null} />
          )}

          <div className="flex flex-wrap justify-center gap-1.5 pt-1">
            {hand.map((c, i) => (
              <PlayingCard
                key={cardKey(c)}
                className="animate-deal"
                style={{ animationDelay: `${i * 35}ms` }}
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
