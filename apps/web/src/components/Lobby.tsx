import { useState } from 'react';
import type { RoomView } from '@thulla/shared-types';
import { sendMessage } from '../lib/socket';
import { getMySound, setMySound } from '../lib/sounds';
import { Badge, Button, panel } from './ui';
import { SoundControls } from './SoundBar';
import SoundPills from './SoundPills';
import SettingsForm from './SettingsForm';
import LockToggle from './LockToggle';

interface Props {
  room: RoomView;
}

export default function Lobby({ room }: Props) {
  const isHost = room.hostId === room.you;
  const count = room.players.length;
  const canStart = isHost && count >= 3;
  const isRematch = room.status === 'gameOver';
  const link = `${location.origin}/r/${room.code}`;
  const whatsapp = `https://wa.me/?text=${encodeURIComponent(`Join my Thulla game: ${link}`)}`;
  const [copied, setCopied] = useState(false);
  const [mine, setMine] = useState(getMySound);

  const copyLink = async () => {
    try {
      await navigator.clipboard.writeText(link);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      window.prompt('Copy this link', link);
    }
  };

  return (
    <div className="flex flex-1 flex-col gap-4">
      <section className={`${panel} text-center`}>
        <p className="text-xs uppercase tracking-[0.3em] text-amber-200/80">Room code</p>
        <p className="mt-1 font-mono text-4xl font-bold tracking-[0.25em] text-amber-300" data-testid="room-code">{room.code}</p>
        <div className="mt-4 grid grid-cols-2 gap-2">
          <Button onClick={copyLink}>{copied ? 'Copied!' : 'Copy link'}</Button>
          <a
            href={whatsapp}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center justify-center gap-2 rounded-xl bg-emerald-600 px-4 py-2.5 text-sm font-semibold text-white hover:bg-emerald-500"
          >
            WhatsApp
          </a>
        </div>
        <LockToggle room={room} className="mt-2 w-full" />
      </section>

      <section className={panel}>
        <div className="mb-3 flex items-center justify-between">
          <h2 className="font-semibold">Players</h2>
          <span className="text-xs text-emerald-200/70">{count} / 10</span>
        </div>
        <ul className="space-y-2">
          {room.players.map((p) => (
            <li key={p.id} className="flex items-center gap-3 rounded-xl bg-black/20 px-3 py-2">
              <span
                className={`h-2.5 w-2.5 shrink-0 rounded-full ${p.connected ? 'bg-emerald-400' : 'bg-slate-500'}`}
                title={p.connected ? 'Connected' : 'Disconnected'}
              />
              <span className="min-w-0 flex-1 truncate">
                {p.name}
                {p.id === room.you && <span className="text-emerald-200/60"> (you)</span>}
              </span>
              {p.id === room.hostId && <Badge tone="gold">Host</Badge>}
              {isHost && p.id !== room.you && (
                <button
                  type="button"
                  onClick={() => sendMessage({ type: 'room:kick', payload: { playerId: p.id } })}
                  className="rounded-lg px-2 py-1 text-xs text-rose-300 hover:bg-rose-500/20"
                >
                  Kick
                </button>
              )}
            </li>
          ))}
        </ul>
      </section>

      <section className={panel} data-testid="sound-board">
        <h2 className="mb-1 font-semibold">Sound board</h2>
        <p className="mb-3 text-xs text-emerald-200/70">
          Tap to hear a sound. Only you hear it; nothing is sent to the table.
        </p>
        <SoundPills adultAllowed={room.settings.adultSounds} />
      </section>

      <section className={panel}>
        <h2 className="mb-1 font-semibold">Your thulla sound</h2>
        <p className="mb-3 text-xs text-emerald-200/70">Plays to everyone whenever you give a thulla.</p>
        <SoundPills
          withNoSound
          adultAllowed={room.settings.adultSounds}
          value={mine}
          onSelect={(id) => {
            setMySound(id);
            setMine(id);
          }}
        />
      </section>

      <section className={panel}>
        <h2 className="mb-3 font-semibold">Settings</h2>
        <SettingsForm settings={room.settings} disabled={!isHost} />
      </section>

      <div className="mt-auto space-y-2 pt-2">
        {isHost ? (
          <>
            <Button
              variant="primary"
              className="w-full py-3 text-base"
              disabled={!canStart}
              data-testid="start-game"
              onClick={() => sendMessage({ type: 'game:start' })}
            >
              {isRematch ? 'Rematch' : 'Start game'}
            </Button>
            {!canStart && <p className="text-center text-xs text-emerald-200/70">Need at least 3 players to start.</p>}
          </>
        ) : (
          <p className="text-center text-sm text-emerald-200/80">Waiting for the host to start the game…</p>
        )}
        <div className="flex justify-center pt-2">
          <SoundControls />
        </div>
      </div>
    </div>
  );
}
