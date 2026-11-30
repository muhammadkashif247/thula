import type { RoomView } from '@thulla/shared-types';
import { sendMessage } from '../lib/socket';
import { Badge, Button, panel } from './ui';
import LockToggle from './LockToggle';

export default function Results({ room }: { room: RoomView }) {
  const isHost = room.hostId === room.you;
  const isGameOver = room.status === 'gameOver';
  const last = room.lastRound;
  const nameOf = (id: string) => room.players.find((p) => p.id === id)?.name ?? id;
  const order = last?.finishOrder ?? [];
  const winner = room.winnerId ? nameOf(room.winnerId) : null;
  const totals = [...room.players].sort((a, b) => a.totalPenalty - b.totalPenalty || a.seat - b.seat);

  return (
    <div className="flex flex-1 flex-col gap-4" data-testid="results">
      <header className="pt-2 text-center">
        <p className="text-xs uppercase tracking-[0.3em] text-amber-200/80">
          {isGameOver ? 'Game over' : `Round ${room.round} over`}
        </p>
        <h2 className="mt-1 text-2xl font-bold">{isGameOver && winner ? `${winner} wins!` : 'Round results'}</h2>
      </header>

      <section className={panel}>
        <h3 className="mb-3 font-semibold">Finish order</h3>
        <ol className="space-y-2">
          {order.map((id, i) => {
            const isBhabhi = last?.bhabhiId === id;
            const pen = last?.penalties[id] ?? 0;
            return (
              <li
                key={id}
                className={`flex items-center gap-3 rounded-xl px-3 py-2 ${
                  isBhabhi ? 'bg-rose-500/25 ring-1 ring-rose-400/60' : 'bg-black/20'
                }`}
              >
                <span className="w-6 text-center font-mono text-emerald-200/80">{i + 1}</span>
                <span className="min-w-0 flex-1 truncate font-semibold">{nameOf(id)}</span>
                {isBhabhi && <Badge tone="danger">Bhabhi</Badge>}
                <span className="w-12 text-right tabular-nums text-amber-200">+{pen}</span>
              </li>
            );
          })}
        </ol>
      </section>

      <section className={panel}>
        <div className="mb-3 flex items-center justify-between">
          <h3 className="font-semibold">Totals</h3>
          <span className="text-xs text-emerald-200/70">Target {room.settings.targetPoints}</span>
        </div>
        <ul className="space-y-2">
          {totals.map((p) => (
            <li key={p.id} className="flex items-center justify-between rounded-xl bg-black/20 px-3 py-2">
              <span className="truncate">
                {p.name}
                {p.id === room.you && <span className="text-emerald-200/60"> (you)</span>}
              </span>
              <span className="tabular-nums font-semibold">{p.totalPenalty}</span>
            </li>
          ))}
        </ul>
      </section>

      <div className="mt-auto space-y-2 pt-2">
        <LockToggle room={room} className="w-full" />
        {isHost ? (
          <Button
            variant="primary"
            className="w-full py-3 text-base"
            onClick={() => sendMessage({ type: 'game:start' })}
          >
            {isGameOver ? 'Rematch' : 'Next round'}
          </Button>
        ) : (
          <p className="text-center text-sm text-emerald-200/80">
            Waiting for the host to {isGameOver ? 'start a rematch' : 'deal the next round'}…
          </p>
        )}
      </div>
    </div>
  );
}
