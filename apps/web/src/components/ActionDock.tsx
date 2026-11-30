import { useEffect, useRef, useState } from 'react';
import ChatPanel from './ChatPanel';
import EmojiPopover from './EmojiPopover';
import SoundsPopover from './SoundsPopover';
import { useStore } from '../store';

type Panel = 'emoji' | 'sounds' | 'chat';

const SOUND_COOLDOWN_MS = 2000;

/** Bottom-right cluster: Emoji, Sounds, Chat. Only one popover is open at a time. */
export default function ActionDock() {
  const [panel, setPanel] = useState<Panel | null>(null);
  const [soundBusy, setSoundBusy] = useState(false);
  const dockRef = useRef<HTMLDivElement>(null);
  const adultAllowed = useStore((s) => s.room?.settings.adultSounds ?? false);
  const soundTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Tapping anywhere outside the dock closes the open popover; Escape closes it too.
  useEffect(() => {
    if (!panel) return;
    const onDown = (e: PointerEvent) => {
      if (!dockRef.current?.contains(e.target as Node)) setPanel(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setPanel(null);
    };
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [panel]);

  useEffect(
    () => () => {
      if (soundTimer.current !== null) clearTimeout(soundTimer.current);
    },
    [],
  );

  const toggle = (p: Panel) => setPanel((cur) => (cur === p ? null : p));
  const close = () => setPanel(null);

  const onSoundSent = () => {
    setSoundBusy(true);
    if (soundTimer.current !== null) clearTimeout(soundTimer.current);
    soundTimer.current = setTimeout(() => setSoundBusy(false), SOUND_COOLDOWN_MS);
    close();
  };

  return (
    <div ref={dockRef} className="fixed right-4 bottom-24 z-40 flex flex-col items-end gap-2">
      <div className="relative">
        <button
          type="button"
          aria-label="Emoji reactions"
          aria-expanded={panel === 'emoji'}
          onClick={() => toggle('emoji')}
          className="flex h-12 w-12 items-center justify-center rounded-full bg-felt-950/95 text-xl shadow-xl shadow-black/50 ring-1 ring-white/15"
        >
          😀
        </button>
        {panel === 'emoji' && <EmojiPopover onSent={close} />}
      </div>

      <div className="relative">
        <button
          type="button"
          aria-label="Soundboard"
          aria-expanded={panel === 'sounds'}
          onClick={() => toggle('sounds')}
          className="flex h-12 w-12 items-center justify-center rounded-full bg-felt-950/95 text-xl shadow-xl shadow-black/50 ring-1 ring-white/15"
        >
          🔊
        </button>
        {panel === 'sounds' && <SoundsPopover adultAllowed={adultAllowed} busy={soundBusy} onSent={onSoundSent} />}
      </div>

      <ChatPanel open={panel === 'chat'} onToggle={() => toggle('chat')} />
    </div>
  );
}
