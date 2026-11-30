import type { PlayerView } from '@thulla/shared-types';
import type { Pt } from '../lib/seats';

/** A timed label above a seat. `at` is client receipt time; it keys the animation so repeats restart it. */
export interface SeatNote {
  text: string;
  at: number;
}

const HUES = [152, 28, 200, 330, 48, 262, 8, 176, 96, 300];

function hue(name: string): number {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return HUES[h % HUES.length];
}

interface Props {
  player: PlayerView;
  at: Pt;
  isMe: boolean;
  isTurn: boolean;
  hit: boolean;
  /** latest chat line from this player, while it is fresh (4 s) */
  bubble?: SeatNote;
  /** latest emoji reaction, while it is fresh (2.5 s) */
  emoji?: SeatNote;
  /** latest soundboard reaction (label), while it is fresh (2.5 s) */
  sound?: SeatNote;
}

/** Only emoji (and whitespace / variation selectors) count as an emoji-only message. */
const isEmojiOnly = (s: string): boolean => /^\p{Extended_Pictographic}+$/u.test(s.replace(/[\s\uFE0F]/g, ''));

export default function Seat({ player, at, isMe, isTurn, hit, bubble, emoji, sound }: Props) {
  const emojiOnly = bubble !== undefined && isEmojiOnly(bubble.text);
  return (
    <div
      className={`absolute z-20 flex w-[4.6rem] -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-0.5 transition-opacity ${
        player.out ? 'opacity-50' : ''
      } ${player.left ? 'opacity-40 grayscale' : ''
      } ${hit ? 'animate-shake' : ''}`}
      style={{ left: `${at.x}%`, top: `${at.y}%` }}
      data-testid="seat"
    >
      {/* Outer wrappers own the centering; the inner elements own the animation, so the keyframes' transform does not drop the centering. */}
      {bubble !== undefined && (
        <div key={bubble.at} className="absolute -top-9 left-1/2 -translate-x-1/2" data-testid="seat-bubble-wrap">
          {emojiOnly ? (
            <div className="animate-thulla text-2xl drop-shadow-lg">{bubble.text}</div>
          ) : (
            <div className="animate-thulla max-w-[8rem] truncate rounded-xl bg-white px-2 py-1 text-xs text-slate-900 shadow-lg" data-testid="seat-bubble">
              {bubble.text}
            </div>
          )}
        </div>
      )}
      {emoji !== undefined && (
        <div key={emoji.at} className="absolute -top-12 left-1/2 -translate-x-1/2" data-testid="seat-emoji-wrap">
          <div className="animate-float text-3xl drop-shadow-lg" data-testid="seat-emoji">
            {emoji.text}
          </div>
        </div>
      )}
      {sound !== undefined && (
        <div key={sound.at} className="absolute -top-7 left-1/2 -translate-x-1/2" data-testid="seat-sound-wrap">
          <span className="block whitespace-nowrap rounded-full bg-black/75 px-2 py-0.5 text-[10px] font-semibold text-amber-200 shadow-lg" data-testid="seat-sound">
            🔊 {sound.text}
          </span>
        </div>
      )}
      <div className="relative">
        {isTurn && <span className="absolute -inset-1.5 animate-ping rounded-full bg-amber-400/50" />}
        <div
          className={`relative flex h-10 w-10 items-center justify-center rounded-full text-base font-bold text-white shadow-lg shadow-black/50 ring-2 transition-all ${
            isTurn ? 'scale-110 ring-amber-300' : 'ring-white/30'
          }`}
          style={{ background: `linear-gradient(145deg, hsl(${hue(player.name)} 55% 45%), hsl(${hue(player.name)} 60% 28%))` }}
        >
          {player.out ? '✓' : player.name.slice(0, 1).toUpperCase()}
          <span
            className={`absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full ring-2 ring-felt-950 ${
              player.connected ? 'bg-emerald-400' : 'bg-slate-500'
            }`}
            title={player.connected ? 'Connected' : 'Disconnected'}
          />
        </div>
      </div>
      <span className={`max-w-full truncate rounded-full px-1.5 text-[11px] font-semibold ${isTurn ? 'bg-amber-400 text-felt-950' : 'bg-black/45'}`}>
        {isMe ? 'You' : player.name}
        {player.left && <span className="ml-1 text-slate-300">Left</span>}
        {player.totalPenalty > 0 && <span className="ml-1 text-rose-300">{player.totalPenalty}</span>}
      </span>
    </div>
  );
}
