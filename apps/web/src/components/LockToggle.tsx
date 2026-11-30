import type { RoomView } from '@thulla/shared-types';
import { sendMessage } from '../lib/socket';

/** Host-only one-tap lock toggle. Renders nothing for other players. */
export default function LockToggle({ room, className = '' }: { room: RoomView; className?: string }) {
  if (room.hostId !== room.you) return null;
  return (
    <button
      type="button"
      aria-pressed={room.locked}
      onClick={() => sendMessage({ type: 'room:lock', payload: { locked: !room.locked } })}
      className={`rounded-xl px-4 py-2.5 text-sm font-semibold ring-1 ring-amber-400/40 hover:bg-amber-400/15 ${className}`}
    >
      {room.locked ? '🔒 Locked · tap to unlock' : '🔓 Unlocked · tap to lock'}
    </button>
  );
}
