import { useEffect, useState } from 'react';
import type { SoundDef } from '@thulla/shared-types';
import { getSounds, loadSounds, previewSound, visibleSounds } from '../lib/sounds';

interface Props {
  adultAllowed: boolean;
  /** Selected sound id, null for "No sound". Only used together with onSelect. */
  value?: string | null;
  /** Given: tapping selects the sound (and previews it). Omitted: preview only. */
  onSelect?: (soundId: string | null) => void;
  /** Adds a "No sound" pill first. */
  withNoSound?: boolean;
}

/** Compact wrapping grid of sound pills. Previews are local to this device. */
export default function SoundPills({ adultAllowed, value, onSelect, withNoSound = false }: Props) {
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

  const options = visibleSounds(list, adultAllowed);
  const selectable = onSelect !== undefined;

  return (
    <div className="grid grid-cols-3 gap-1.5 min-[480px]:grid-cols-4 md:grid-cols-5" data-testid="sound-pills">
      {withNoSound && (
        <button
          type="button"
          onClick={() => onSelect?.(null)}
          aria-pressed={value === null}
          className={`rounded-full border border-dashed px-2 py-1.5 text-center text-[11px] leading-tight transition ${
            value === null
              ? 'border-white bg-white/25 font-semibold text-white'
              : 'border-white/30 text-emerald-100/80 hover:bg-white/10'
          }`}
        >
          No sound
        </button>
      )}
      {options.map((s) => {
        const active = selectable && value === s.id;
        return (
          <button
            key={s.id}
            type="button"
            title={s.label}
            aria-pressed={selectable ? active : undefined}
            onClick={() => {
              previewSound(s.id);
              onSelect?.(s.id);
            }}
            className={`rounded-full px-2 py-1.5 text-center text-[11px] leading-tight transition ${
              active
                ? 'bg-amber-400 font-semibold text-felt-950'
                : 'bg-white/10 text-emerald-50 hover:bg-white/20'
            }`}
          >
            {s.label}
          </button>
        );
      })}
    </div>
  );
}
