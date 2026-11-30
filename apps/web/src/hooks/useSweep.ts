import { useEffect, useRef, useState } from 'react';
import type { RoundResult } from '@thulla/shared-types';

export type SweepPhase = 'in' | 'landed' | 'out';

/** After each resolved trick, plays in -> landed -> out, then clears. Skips an event that predates mount. */
export function useSweep(event: RoundResult | null, seq: number) {
  const first = useRef(seq);
  const [s, setS] = useState<{ event: RoundResult; phase: SweepPhase } | null>(null);
  useEffect(() => {
    if (!event || seq === first.current) return;
    setS({ event, phase: 'in' });
    const t = [
      setTimeout(() => setS((x) => x && { ...x, phase: 'landed' }), 30),
      setTimeout(() => setS((x) => x && { ...x, phase: 'out' }), 800),
      setTimeout(() => setS(null), 1500),
    ];
    return () => t.forEach(clearTimeout);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seq]);
  return s;
}
