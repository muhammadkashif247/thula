import { useState } from 'react';
import { getVolume, isMuted, setMuted, setVolume } from '../lib/sounds';
import SoundPills from './SoundPills';
import { panel } from './ui';

interface Props {
  value: string | null;
  onChange: (soundId: string | null) => void;
  adultAllowed: boolean;
}

/** Shown when the player is about to give a thulla: pick a sound for the play. */
export default function SoundBar({ value, onChange, adultAllowed }: Props) {
  return (
    <div className={`${panel} w-full p-3`} data-testid="sound-bar">
      <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-amber-200">
        Off-suit: pick a sound for your thulla
      </p>
      <div className="max-h-[40svh] overflow-y-auto overscroll-contain">
        <SoundPills withNoSound adultAllowed={adultAllowed} value={value} onSelect={onChange} />
      </div>
    </div>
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
