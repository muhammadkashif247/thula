import { Link } from 'react-router-dom';
import type { ReactNode } from 'react';
import { panel } from './ui';

/** A full-card message for a room that cannot be entered, with a way back home. */
export default function RoomMessage({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className={`${panel} mt-10 space-y-4 text-center`} role="alert">
      <h1 className="text-xl font-bold">{title}</h1>
      {children && <p className="text-sm text-emerald-200/80">{children}</p>}
      <Link to="/" className="inline-block rounded-xl bg-amber-400 px-4 py-2.5 font-semibold text-felt-950">
        Back to home
      </Link>
    </div>
  );
}
