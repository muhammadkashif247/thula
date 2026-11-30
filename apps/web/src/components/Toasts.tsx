import { useEffect, useRef, useState } from 'react';
import type { RoomView } from '@thulla/shared-types';
import { useStore } from '../store';
import { diffRoomEvents } from '../lib/roomEvents';

const TOAST_MS = 2500;
const MAX_TOASTS = 3;

interface Toast {
  id: number;
  text: string;
}

/** Top-centre join/leave/host notices, derived from consecutive room states. Rendered once in RoomPage. */
export default function Toasts() {
  const room = useStore((s) => s.room);
  const [items, setItems] = useState<Toast[]>([]);
  const prev = useRef<RoomView | null>(null);
  const seq = useRef(0);
  const timers = useRef(new Map<number, ReturnType<typeof setTimeout>>());

  useEffect(() => {
    const before = prev.current;
    prev.current = room;
    // The store clears room on every (re)connect, so the first state after one has no predecessor and is skipped.
    if (!room || !before || before.code !== room.code) return;
    const texts = diffRoomEvents({
      prevPlayers: before.players,
      nextPlayers: room.players,
      prevHostId: before.hostId,
      nextHostId: room.hostId,
      me: room.you,
    });
    if (texts.length === 0) return;
    const added = texts.map((text) => ({ id: ++seq.current, text }));
    setItems((cur) => [...cur, ...added].slice(-MAX_TOASTS));
    for (const t of added) {
      const handle = setTimeout(() => {
        timers.current.delete(t.id);
        setItems((cur) => cur.filter((i) => i.id !== t.id));
      }, TOAST_MS);
      timers.current.set(t.id, handle);
    }
  }, [room]);

  useEffect(() => {
    const pending = timers.current;
    return () => {
      pending.forEach(clearTimeout);
      pending.clear();
    };
  }, []);

  return (
    <div role="status" aria-live="polite" className="pointer-events-none fixed inset-x-0 top-16 z-50 flex flex-col items-center gap-2">
      {items.map((t) => (
        <div key={t.id} className="rounded-full bg-felt-950/95 px-4 py-1.5 text-sm text-amber-100 shadow-lg ring-1 ring-white/15">
          {t.text}
        </div>
      ))}
    </div>
  );
}
