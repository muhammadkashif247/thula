import { useEffect, useState } from 'react';
import type { SoundDef } from '@thulla/shared-types';
import { getSounds, loadSounds, visibleSounds } from '../lib/sounds';
import { sendMessage } from '../lib/socket';

interface Props {
  adultAllowed: boolean;
  /** true for 2 s after a send; the server rate-limits sounds */
  busy: boolean;
  onSent: () => void;
}

/** Grid of sound pills. One tap plays the clip for the whole table and closes the popover. */
export default function SoundsPopover({ adultAllowed, busy, onSent }: Props) {
  const [list, setList] = useState<SoundDef[]>(() => getSounds());

  useEffect(() => {
    let alive = true;
    void loadSounds().then((l) => {
      if (alive) setList(l);
    });
    return () => {
      alive = false;
    };
  }, []);

  return (
    <div className="absolute bottom-0 right-14 grid max-h-[50vh] w-[min(18rem,calc(100vw-5rem))] grid-cols-3 gap-1.5 overflow-y-auto rounded-2xl bg-felt-950/95 p-2 shadow-2xl shadow-black/60 ring-1 ring-white/10">
      {visibleSounds(list, adultAllowed).map((s) => (
        <button
          key={s.id}
          type="button"
          title={s.label}
          disabled={busy}
          onClick={() => {
            sendMessage({ type: 'sound:play', payload: { soundId: s.id } });
            onSent();
          }}
          className="rounded-full bg-white/10 px-2 py-2 text-center text-[11px] leading-tight text-emerald-50 transition hover:bg-white/20 active:scale-95 disabled:opacity-40"
        >
          {s.label}
        </button>
      ))}
    </div>
  );
}
