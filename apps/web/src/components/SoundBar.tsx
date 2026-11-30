import { useState } from 'react';
import { getSounds, getVolume, setVolume } from '../lib/sounds';
import SoundPills from './SoundPills';
import { panel } from './ui';

interface Props {
  value: string | null;
  onChange: (soundId: string | null) => void;
  adultAllowed: boolean;
}

/**
 * Shown when the player is about to give a thulla: a one-line summary of the saved sound.
 * "Change" expands the full grid; picking a sound collapses it again.
 */
export default function SoundBar({ value, onChange, adultAllowed }: Props) {
  const [open, setOpen] = useState(false);

  if (!open) {
    const label = value === null ? null : (getSounds().find((s) => s.id === value)?.label ?? value);
    return (
      <div
        className={`${panel} flex w-full items-center justify-between gap-2 px-3 py-2 text-sm`}
        data-testid="sound-bar"
      >
        <span className="min-w-0 truncate">
          {label === null ? '🔇 No thulla sound · ' : `🔊 ${label} · `}
          <button
            type="button"
            onClick={() => setOpen(true)}
            className="font-semibold text-amber-200 underline decoration-dotted underline-offset-4"
          >
            {label === null ? 'Pick' : 'Change'}
          </button>
        </span>
      </div>
    );
  }

  return (
    <div className={`${panel} w-full p-3`} data-testid="sound-bar">
      <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-amber-200">
        Your thulla sound (saved for next time)
      </p>
      <div className="max-h-[40svh] overflow-y-auto overscroll-contain">
        <SoundPills
          withNoSound
          adultAllowed={adultAllowed}
          value={value}
          onSelect={(id) => {
            onChange(id);
            setOpen(false);
          }}
        />
      </div>
    </div>
  );
}

/** Volume slider, persisted in localStorage. Mute lives in the room header. */
export function SoundControls() {
  const [volume, setVolumeState] = useState(getVolume);

  return (
    <div className="flex items-center gap-2 text-xs">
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
