import { useEffect, useState, type ReactNode } from 'react';
import type { SoundDef } from '@thulla/shared-types';
import { getSounds, getVolume, isMuted, loadSounds, playSound, setMuted, setVolume } from '../lib/sounds';
import { panel } from './ui';

interface Props {
  value: string | null;
  onChange: (soundId: string | null) => void;
  adultAllowed: boolean;
}

/** Shown when the player is about to give a thulla: pick a sound for the play. */
export default function SoundBar({ value, onChange, adultAllowed }: Props) {
  const [list, setList] = useState<SoundDef[]>(() => getSounds());

  useEffect(() => {
    let alive = true;
    loadSounds().then((l) => {
      if (alive) setList(l);
    });
    return () => {
      alive = false;
    };
  }, []);

  const options = list.filter((s) => s.pack === 'classic' || adultAllowed);

  return (
    <div className={`${panel} w-full`} data-testid="sound-bar">
      <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-amber-200">
        Off-suit: pick a sound for your thulla
      </p>
      <div className="flex flex-wrap gap-2">
        <Chip active={value === null} onClick={() => onChange(null)}>
          No sound
        </Chip>
        {options.map((s) => (
          <Chip
            key={s.id}
            active={value === s.id}
            onClick={() => {
              onChange(s.id);
              playSound(s.id);
            }}
          >
            {s.label}
          </Chip>
        ))}
      </div>
    </div>
  );
}

function Chip({ active, onClick, children }: { active: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      className={`rounded-full px-3 py-1.5 text-sm transition ${
        active ? 'bg-amber-400 font-semibold text-felt-950' : 'bg-white/10 text-emerald-50 hover:bg-white/20'
      }`}
    >
      {children}
    </button>
  );
}

/** Mute toggle and volume slider, persisted in localStorage. */
export function SoundControls() {
  const [muted, setMutedState] = useState(isMuted);
  const [volume, setVolumeState] = useState(getVolume);

  return (
    <div className="flex items-center gap-2 text-xs">
      <button
        type="button"
        aria-pressed={muted}
        onClick={() => {
          const next = !muted;
          setMuted(next);
          setMutedState(next);
        }}
        className="rounded-lg bg-white/10 px-2 py-1 text-emerald-50 hover:bg-white/20"
      >
        {muted ? 'Sound off' : 'Sound on'}
      </button>
      <input
        type="range"
        min={0}
        max={1}
        step={0.05}
        value={volume}
        aria-label="Volume"
        className="w-20 accent-amber-400"
        onChange={(e) => {
          const v = Number(e.target.value);
          setVolume(v);
          setVolumeState(v);
        }}
      />
    </div>
  );
}
