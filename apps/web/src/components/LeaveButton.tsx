import { useState } from 'react';
import { sendMessage } from '../lib/socket';
import { Button, panel } from './ui';

/** Header "Leave" with a confirm dialog. Mid-game the seat is auto-played until the round ends. */
export default function LeaveButton({ playing }: { playing: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="rounded-lg bg-white/10 px-2 py-1 text-xs text-emerald-100 hover:bg-white/20"
      >
        Leave
      </button>
      {open && (
        <div role="dialog" aria-modal="true" aria-labelledby="leave-title" className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-5">
          <div className={`${panel} w-full max-w-sm space-y-4 bg-felt-950`}>
            <h2 id="leave-title" className="text-lg font-bold">Leave this game?</h2>
            {playing && <p className="text-sm text-emerald-200/80">Your cards will be auto-played until the round ends.</p>}
            <div className="grid grid-cols-2 gap-2">
              <Button onClick={() => setOpen(false)}>Stay</Button>
              <Button variant="danger" onClick={() => sendMessage({ type: 'room:leave' })}>
                Leave
              </Button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
