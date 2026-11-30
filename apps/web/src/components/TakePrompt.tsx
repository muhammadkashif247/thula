import type { RoomView } from '@thulla/shared-types';
import { sendMessage } from '../lib/socket';
import { Button } from './ui';

interface Props {
  room: RoomView;
}

/** Take-cards request: a modal for the target, a small banner for everyone else. */
export default function TakePrompt({ room }: Props) {
  const req = room.takeRequest;
  if (!req) return null;

  const nameOf = (id: string) => room.players.find((p) => p.id === id)?.name ?? id;
  const fromName = nameOf(req.from);
  const toName = nameOf(req.to);

  if (req.to === room.you) {
    const answer = (accept: boolean) => sendMessage({ type: 'take:answer', payload: { accept } });
    return (
      <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
        <div
          role="dialog"
          aria-modal="true"
          data-testid="take-prompt"
          className="w-full max-w-sm rounded-2xl bg-felt-950/95 p-5 text-center ring-1 ring-amber-400/60 shadow-2xl"
        >
          <p className="text-sm text-emerald-50">
            <span className="font-semibold text-amber-200">{fromName}</span> wants to take all your cards. If you
            accept, you get away!
          </p>
          <div className="mt-4 grid grid-cols-2 gap-3">
            <Button variant="primary" data-testid="take-accept" onClick={() => answer(true)}>
              Accept
            </Button>
            <Button variant="secondary" data-testid="take-deny" onClick={() => answer(false)}>
              Deny
            </Button>
          </div>
        </div>
      </div>
    );
  }

  if (req.from === room.you) return null;

  return (
    <div
      data-testid="take-banner"
      className="pointer-events-none fixed inset-x-0 top-3 z-40 flex justify-center px-4"
    >
      <span className="rounded-full bg-felt-950/90 px-3 py-1 text-xs text-amber-200 ring-1 ring-amber-400/40">
        {fromName} asked to take {toName}&apos;s cards
      </span>
    </div>
  );
}
