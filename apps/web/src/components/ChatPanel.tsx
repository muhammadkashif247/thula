import { useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { sendMessage } from '../lib/socket';
import { useStore } from '../store';

function timeLabel(at: number): string {
  return new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

interface Props {
  open: boolean;
  onToggle: () => void;
}

/** Chat button with unread dot, plus the chat popover to its left when open. */
export default function ChatPanel({ open, onToggle }: Props) {
  const [text, setText] = useState('');
  const [seenSeq, setSeenSeq] = useState(0);
  const chat = useStore((s) => s.chat);
  const chatSeq = useStore((s) => s.chatSeq);
  const players = useStore((s) => s.room?.players ?? []);
  const listRef = useRef<HTMLDivElement>(null);

  const unread = !open && chatSeq > seenSeq;

  useEffect(() => {
    if (open) setSeenSeq(chatSeq);
  }, [open, chatSeq]);

  useEffect(() => {
    if (open && listRef.current) listRef.current.scrollTop = listRef.current.scrollHeight;
  }, [open, chat.length]);

  const nameOf = (id: string) => players.find((p) => p.id === id)?.name ?? 'Player';

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    const value = text.trim();
    if (!value) return;
    sendMessage({ type: 'chat:send', payload: { text: value } });
    setText('');
  };

  return (
    <div className="relative">
      <button
        type="button"
        aria-label={open ? 'Close chat' : 'Open chat'}
        onClick={onToggle}
        className="relative flex h-12 w-12 items-center justify-center rounded-full bg-felt-950/95 text-xl shadow-xl shadow-black/50 ring-1 ring-white/15"
      >
        💬
        {unread && <span className="absolute right-0 top-0 h-3 w-3 rounded-full bg-rose-500 ring-2 ring-felt-950" data-testid="chat-unread" />}
      </button>

      {open && (
        <div className="absolute bottom-0 right-14 flex max-h-[60vh] w-[min(22rem,calc(100vw-5rem))] flex-col gap-2 rounded-2xl bg-felt-950/95 p-3 text-sm shadow-2xl shadow-black/60 ring-1 ring-white/10">
          <div ref={listRef} className="min-h-24 flex-1 space-y-1.5 overflow-y-auto pr-1">
            {chat.length === 0 && <p className="py-6 text-center text-xs text-emerald-200/60">No messages yet</p>}
            {chat.map((m, i) => (
              <div key={`${m.receivedAt}-${i}`} className="break-words">
                <span className="text-[10px] text-emerald-200/50">{timeLabel(m.receivedAt)} </span>
                <span className="font-semibold text-amber-300">{nameOf(m.playerId)}</span>
                <span className="text-emerald-50">: {m.text}</span>
              </div>
            ))}
          </div>

          <form onSubmit={onSubmit} className="flex gap-2">
            <input
              value={text}
              onChange={(e) => setText(e.target.value)}
              maxLength={200}
              placeholder="Say something"
              className="min-w-0 flex-1 rounded-xl bg-black/30 px-3 py-2 text-white placeholder:text-emerald-200/40 ring-1 ring-white/10 focus:outline-none focus:ring-amber-300"
            />
            <button type="submit" className="rounded-xl bg-amber-400 px-3 py-2 font-semibold text-felt-950">
              Send
            </button>
          </form>
        </div>
      )}
    </div>
  );
}
