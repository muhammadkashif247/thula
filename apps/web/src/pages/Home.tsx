import { useState, type FormEvent } from 'react';
import { useNavigate } from 'react-router-dom';
import { createRoom, HttpError, roomInfo } from '../lib/api';
import { Button, input, panel } from '../components/ui';

export default function Home() {
  const navigate = useNavigate();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [joinCode, setJoinCode] = useState('');

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const code = await createRoom();
      navigate(`/r/${code}`);
    } catch (err) {
      const status = err instanceof HttpError ? err.status : 0;
      setError(
        status === 429
          ? 'Too many rooms — try again in a minute'
          : status === 503
            ? 'Server is busy — try again soon'
            : 'Could not create a room. Try again.',
      );
      setBusy(false);
    }
  };

  const join = async (e: FormEvent) => {
    e.preventDefault();
    const code = joinCode.trim().toUpperCase();
    if (code.length !== 6) {
      setError('Room codes are 6 characters.');
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const info = await roomInfo(code);
      if (info) navigate(`/r/${code}`);
      else setError(`No room with code ${code}.`);
    } catch {
      setError('Network error. Try again.');
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-md flex-col justify-center gap-8 px-5 py-10">
      <header className="text-center">
        <p className="text-5xl leading-none text-amber-300" aria-hidden="true">
          ♠ ♥ ♦ ♣
        </p>
        <h1 className="mt-4 text-4xl font-black tracking-tight">Thulla</h1>
        <p className="mt-2 text-sm text-emerald-200/80">The Bhabhi card game, online with your friends.</p>
      </header>

      <section className={`${panel} space-y-3`}>
        <Button variant="primary" className="w-full py-3 text-base" onClick={create} disabled={busy} data-testid="create-room">
          Create room
        </Button>
        <p className="text-center text-xs text-emerald-200/70">You will get a link to share. Up to 10 players.</p>
      </section>

      <section className={`${panel} space-y-3`}>
        <form onSubmit={join} className="space-y-3">
          <label htmlFor="join-code" className="block text-sm text-emerald-200">
            Have a code?
          </label>
          <div className="flex gap-2">
            <input
              id="join-code"
              className={`${input} font-mono uppercase tracking-[0.2em]`}
              value={joinCode}
              onChange={(e) => setJoinCode(e.target.value.toUpperCase().replace(/[^A-Z0-9]/g, ''))}
              maxLength={6}
              placeholder="K7MQ2X"
              autoCapitalize="characters"
              autoCorrect="off"
              spellCheck={false}
            />
            <Button type="submit" disabled={busy || joinCode.length === 0}>
              Join
            </Button>
          </div>
        </form>
      </section>

      {error && (
        <p className="text-center text-sm text-rose-300" role="alert">
          {error}
        </p>
      )}
    </main>
  );
}
