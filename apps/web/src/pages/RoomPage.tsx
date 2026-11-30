import { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { useStore } from '../store';
import { ThullaSocket } from '../lib/socket';
import { getGuestId, getSavedName, saveName } from '../lib/identity';
import { loadSounds } from '../lib/sounds';
import Lobby from '../components/Lobby';
import Table from '../components/Table';
import Results from '../components/Results';
import NameForm from '../components/NameForm';
import ActionDock from '../components/ActionDock';
import MuteButton from '../components/MuteButton';
import LeaveButton from '../components/LeaveButton';
import RoomMessage from '../components/RoomMessage';
import Toasts from '../components/Toasts';
import { panel } from '../components/ui';

/** Join-time errors that end the page with a message card. */
const FATAL_TEXT: Record<string, { title: string; body?: string }> = {
  ROOM_NOT_FOUND: { title: 'This room has ended' },
  ROOM_LOCKED: { title: 'This room is locked' },
  ROOM_FULL: { title: 'This room is full', body: 'Rooms hold up to 10 players.' },
  GAME_IN_PROGRESS: { title: 'A game is already in progress in this room' },
};

export default function RoomPage() {
  const params = useParams();
  const code = (params.code ?? '').toUpperCase();
  const [name, setName] = useState(getSavedName);
  const [guestId] = useState(getGuestId);
  const [joinAttempt, setJoinAttempt] = useState(0);
  const [toastOpen, setToastOpen] = useState(false);

  const room = useStore((s) => s.room);
  const conn = useStore((s) => s.conn);
  const hand = useStore((s) => s.hand);
  const legal = useStore((s) => s.legal);
  const thullaEvent = useStore((s) => s.thullaEvent);
  const error = useStore((s) => s.error);
  const errorSeq = useStore((s) => s.errorSeq);
  const leftRoom = useStore((s) => s.leftRoom);
  const navigate = useNavigate();

  useEffect(() => {
    void loadSounds();
  }, []);

  useEffect(() => {
    if (!name) return;
    const sock = new ThullaSocket({ code, name, guestId });
    sock.start();
    return () => {
      sock.close();
      useStore.getState().reset();
    };
  }, [code, name, guestId, joinAttempt]);

  useEffect(() => {
    if (leftRoom) navigate('/', { replace: true });
  }, [leftRoom, navigate]);

  useEffect(() => {
    if (!error) return;
    setToastOpen(true);
    const t = setTimeout(() => setToastOpen(false), 3500);
    return () => clearTimeout(t);
    // errorSeq makes repeated identical errors re-open the toast
  }, [error, errorSeq]);

  const badName = !room && error?.code === 'BAD_NAME' ? error : null;
  const fatal = !room && error && FATAL_TEXT[error.code] ? error : null;
  const kicked = error?.code === 'KICKED';
  const otherTab = error?.code === 'OTHER_TAB';

  const shell = (children: React.ReactNode) => (
    <div className="mx-auto flex min-h-dvh w-full max-w-md flex-col px-4 pb-6 pt-4">
      <header className="mb-4 flex items-center justify-between gap-2">
        <Link to="/" className="text-lg font-black tracking-tight">
          ♠ Thulla
        </Link>
        <div className="flex items-center gap-3 text-xs text-emerald-200/80">
          <span className="flex items-center gap-1.5">
            <span
              className={`h-2 w-2 rounded-full ${
                conn === 'open' ? 'bg-emerald-400' : conn === 'connecting' ? 'bg-amber-300' : 'bg-rose-400'
              }`}
            />
            {conn === 'open' ? 'Live' : conn === 'connecting' ? 'Connecting' : 'Offline'}
          </span>
          <span className="font-mono tracking-widest">{code}</span>
          {room?.locked && <span className="rounded-full bg-amber-400/15 px-2 py-0.5 text-amber-200">🔒 Locked</span>}
          {room && <MuteButton />}
          {room && <LeaveButton playing={room.status === 'playing'} />}
          {room && (
            <button
              type="button"
              className="underline decoration-dotted underline-offset-4 hover:text-amber-200"
              onClick={() => setName('')}
            >
              Change name
            </button>
          )}
        </div>
      </header>

      {children}
      <Toasts />

      {error && toastOpen && (
        <div
          role="alert"
          className="fixed inset-x-4 bottom-6 z-40 mx-auto max-w-md rounded-xl bg-rose-600 px-4 py-3 text-sm text-white shadow-xl"
        >
          {error.message}
        </div>
      )}
    </div>
  );

  if (!name || badName) {
    return shell(
      <div className="flex flex-1 flex-col items-center justify-center gap-4">
        <h1 className="text-center text-2xl font-bold">Join room {code}</h1>
        <NameForm
          initial={getSavedName()}
          error={badName?.message ?? null}
          onSubmit={(n) => {
            saveName(n);
            setName(n);
            setJoinAttempt((k) => k + 1);
          }}
        />
      </div>,
    );
  }

  if (kicked) {
    return shell(<RoomMessage title="You were removed from this room">The host removed you from this table.</RoomMessage>);
  }

  if (otherTab) {
    return shell(
      <div className={`${panel} mt-10 space-y-4 text-center`}>
        <h1 className="text-xl font-bold">This game is open in another tab</h1>
        <p className="text-sm text-emerald-200/80">Use this tab to continue playing here instead.</p>
        <button
          type="button"
          onClick={() => window.location.reload()}
          className="inline-block rounded-xl bg-amber-400 px-4 py-2.5 font-semibold text-felt-950"
        >
          Use this tab
        </button>
        <div>
          <Link to="/" className="text-sm underline decoration-dotted underline-offset-4">
            Home
          </Link>
        </div>
      </div>,
    );
  }

  if (!room) {
    if (fatal) {
      const text = FATAL_TEXT[fatal.code];
      return shell(<RoomMessage title={text.title}>{text.body}</RoomMessage>);
    }
    return shell(<p className="mt-16 text-center text-emerald-200/80">Connecting to room…</p>);
  }

  let body: React.ReactNode;
  if (room.status === 'lobby') {
    body = <Lobby room={room} />;
  } else if (room.status === 'playing') {
    body = <Table room={room} hand={hand} legal={legal} thullaEvent={thullaEvent} />;
  } else {
    body = <Results room={room} />;
  }

  return shell(
    <>
      <div className="flex flex-1 flex-col">{body}</div>
      <ActionDock />
    </>,
  );
}
