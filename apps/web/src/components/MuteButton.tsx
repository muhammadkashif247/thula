import { useState } from 'react';
import { isMuted, setMuted, stopAllSounds } from '../lib/sounds';

/** One-tap mute for every sound in the room (reactions, soundboard, round sounds). */
export default function MuteButton() {
  const [muted, setMutedState] = useState(isMuted);

  const toggle = () => {
    const next = !muted;
    setMuted(next);
    if (next) stopAllSounds();
    setMutedState(next);
  };

  return (
    <button
      type="button"
      aria-label={muted ? 'Unmute sounds' : 'Mute sounds'}
      aria-pressed={muted}
      onClick={toggle}
      className="flex h-8 w-8 items-center justify-center rounded-lg bg-white/10 text-base hover:bg-white/20"
    >
      {muted ? '🔇' : '🔊'}
    </button>
  );
}
