import { useEffect, useState } from 'react';
import type { ThullaEvent } from '../store';

interface Props {
  event: ThullaEvent | null;
  nameOf: (id: string) => string;
}

/** Big THULLA! banner shown for 2 seconds after a thulla trick resolves. */
export default function ThullaBanner({ event, nameOf }: Props) {
  const [shown, setShown] = useState<ThullaEvent | null>(null);

  useEffect(() => {
    if (!event) return;
    setShown(event);
    const t = setTimeout(() => setShown(null), 2000);
    return () => clearTimeout(t);
  }, [event]);

  if (!shown) return null;

  const from = shown.fromPlayer ? nameOf(shown.fromPlayer) : 'Someone';
  const winner = nameOf(shown.winner);

  return (
    <div className="pointer-events-none fixed inset-x-0 top-1/3 z-50 flex justify-center px-4" role="status">
      <div key={shown.seq} className="animate-thulla rounded-3xl bg-felt-950/90 px-6 py-4 text-center shadow-2xl shadow-black/60 ring-2 ring-amber-400">
        <p className="text-5xl font-black tracking-tight text-amber-300 drop-shadow">THULLA!</p>
        <p className="mt-1 text-sm text-emerald-100">
          {from} → {winner}
        </p>
      </div>
    </div>
  );
}
