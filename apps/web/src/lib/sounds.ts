import type { SoundDef } from '@thulla/shared-types';

const MUTED_KEY = 'thulla.muted';
const VOLUME_KEY = 'thulla.volume';
const DEFAULT_VOLUME = 0.8;
/** Local previews play at this fraction of the normal volume. */
const PREVIEW_SCALE = 0.35;

let sounds: SoundDef[] = [];
const elements = new Map<string, HTMLAudioElement>();
let loading: Promise<SoundDef[]> | null = null;
let unlockInstalled = false;

/** Fetches /api/sounds once and preloads every clip. Safe to call repeatedly. */
export function loadSounds(): Promise<SoundDef[]> {
  if (!loading) {
    loading = fetch('/api/sounds')
      .then((res) => {
        if (!res.ok) throw new Error(`sounds ${res.status}`);
        return res.json() as Promise<SoundDef[]>;
      })
      .then((list) => {
        sounds = list;
        for (const s of list) {
          if (elements.has(s.id)) continue;
          const el = new Audio(s.file);
          el.preload = 'auto';
          elements.set(s.id, el);
        }
        installUnlock();
        return list;
      })
      .catch(() => {
        loading = null;
        return [];
      });
  }
  return loading;
}

export function getSounds(): SoundDef[] {
  return sounds;
}

export function isMuted(): boolean {
  return localStorage.getItem(MUTED_KEY) === '1';
}

export function setMuted(muted: boolean): void {
  localStorage.setItem(MUTED_KEY, muted ? '1' : '0');
}

export function getVolume(): number {
  const raw = localStorage.getItem(VOLUME_KEY);
  if (raw === null) return DEFAULT_VOLUME;
  const v = Number(raw);
  return Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : DEFAULT_VOLUME;
}

export function setVolume(volume: number): void {
  localStorage.setItem(VOLUME_KEY, String(Math.min(1, Math.max(0, volume))));
}

/** Sounds a player may pick: adult clips only when adult sounds are on. */
export function visibleSounds(list: SoundDef[], adultAllowed: boolean): SoundDef[] {
  return list.filter((s) => s.pack === 'classic' || adultAllowed);
}

/** Plays a preloaded clip. Clones the element so overlapping plays work. */
export function playSound(id: string | null | undefined, scale = 1): void {
  if (!id || isMuted()) return;
  const base = elements.get(id);
  if (!base) return;
  const el = base.cloneNode() as HTMLAudioElement;
  el.volume = Math.min(1, getVolume() * scale);
  el.play().catch(() => {
    /* autoplay blocked before the first user gesture; ignore */
  });
}

/** Plays a clip quietly on this device only. Nothing is sent to the server. */
export function previewSound(id: string): void {
  playSound(id, PREVIEW_SCALE);
}

/** Browsers block audio until a user gesture; touch each element once on the first gesture. */
function installUnlock(): void {
  if (unlockInstalled || typeof window === 'undefined') return;
  unlockInstalled = true;
  const unlock = () => {
    for (const el of elements.values()) {
      el.muted = true;
      el
        .play()
        .then(() => {
          el.pause();
          el.currentTime = 0;
          el.muted = false;
        })
        .catch(() => {
          el.muted = false;
        });
    }
  };
  window.addEventListener('pointerdown', unlock, { once: true });
  window.addEventListener('keydown', unlock, { once: true });
}
