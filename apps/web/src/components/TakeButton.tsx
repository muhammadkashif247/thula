import { useEffect, useRef, useState } from 'react';
import { sendMessage } from '../lib/socket';
import { Button } from './ui';

const HINT_TEXT = 'Only after the player on your left gives you a thulla';
const HINT_MS = 2000;

interface Props {
  /** whose cards I may take now; null when I hold no take credit */
  targetName: string | null;
}

/**
 * Take-cards button. Greyed out (not disabled, so taps still register) when there is no credit.
 * The root and the live region stay mounted, so a room update never drops the hint.
 */
export default function TakeButton({ targetName }: Props) {
  const [hint, setHint] = useState('');
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(
    () => () => {
      if (timer.current !== null) clearTimeout(timer.current);
    },
    [],
  );

  return (
    <div className="relative flex justify-center">
      <div
        role="status"
        aria-live="polite"
        className={`absolute bottom-full mb-2 w-[min(18rem,100%)] rounded-xl bg-slate-900 px-3 py-2 text-center text-xs text-white shadow-lg transition-opacity ${hint ? 'opacity-100' : 'pointer-events-none opacity-0'}`}
      >
        {hint}
      </div>
      {targetName !== null ? (
        <Button
          variant="secondary"
          data-testid="take-button"
          className="h-9 rounded-full"
          onClick={() => sendMessage({ type: 'take:request' })}
        >
          Take {targetName}&apos;s cards
        </Button>
      ) : (
        <Button
          variant="secondary"
          aria-disabled="true"
          data-testid="take-button"
          className="h-9 rounded-full opacity-40"
          onClick={() => {
            setHint(HINT_TEXT);
            if (timer.current !== null) clearTimeout(timer.current);
            timer.current = setTimeout(() => setHint(''), HINT_MS);
          }}
        >
          Take cards
        </Button>
      )}
    </div>
  );
}
