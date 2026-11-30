import { REACTION_EMOJIS } from '../lib/emojis';
import { sendMessage } from '../lib/socket';

/** 4-column emoji grid. One tap sends the reaction and closes the popover. */
export default function EmojiPopover({ onSent }: { onSent: () => void }) {
  return (
    <div className="absolute bottom-0 right-14 grid w-max grid-cols-[repeat(4,2.75rem)] gap-1 rounded-2xl bg-felt-950/95 p-2 shadow-2xl shadow-black/60 ring-1 ring-white/10">
      {REACTION_EMOJIS.map((e) => (
        <button
          key={e}
          type="button"
          aria-label={`Send ${e}`}
          onClick={() => {
            sendMessage({ type: 'emoji:send', payload: { emoji: e } });
            onSent();
          }}
          className="flex h-11 w-11 items-center justify-center rounded-xl text-2xl hover:bg-white/10 active:scale-90"
        >
          {e}
        </button>
      ))}
    </div>
  );
}
