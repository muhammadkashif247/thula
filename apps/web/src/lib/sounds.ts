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
  try {
    return localStorage.getItem(MUTED_KEY) === '1';
  } catch {
    return false;
  }
}

export function setMuted(muted: boolean): void {
  try {
    localStorage.setItem(MUTED_KEY, muted ? '1' : '0');
  } catch {
    /* storage unavailable: the mute just isn't remembered */
  }
}

export function getVolume(): number {
  let raw: string | null;
  try {
    raw = localStorage.getItem(VOLUME_KEY);
  } catch {
    return DEFAULT_VOLUME;
  }
  if (raw === null) return DEFAULT_VOLUME;
  const v = Number(raw);
  return Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : DEFAULT_VOLUME;
}

export function setVolume(volume: number): void {
  try {
    localStorage.setItem(VOLUME_KEY, String(Math.min(1, Math.max(0, volume))));
  } catch {
    /* storage unavailable: the volume just isn't remembered */
  }
}

const MY_SOUND_KEY = 'thulla.mySound';

/** The thulla sound this device remembers, or null if none is saved (or storage is unavailable). */
export function getMySound(): string | null {
  try {
    return localStorage.getItem(MY_SOUND_KEY);
  } catch {
    return null;
  }
}

/** Saves the thulla sound for this device. null clears it. */
export function setMySound(id: string | null): void {
  try {
    if (id === null) localStorage.removeItem(MY_SOUND_KEY);
    else localStorage.setItem(MY_SOUND_KEY, id);
  } catch {
    /* storage unavailable (private mode, blocked): the choice just isn't remembered */
  }
}

/** Sounds a player may pick: adult clips only when adult sounds are on. */
export function visibleSounds(list: SoundDef[], adultAllowed: boolean): SoundDef[] {
  return list.filter((s) => s.pack === 'classic' || adultAllowed);
}

/** Clips started by playSound that have not finished yet, so mute can cut them off. */
const playing = new Set<HTMLAudioElement>();

/** Plays a preloaded clip. Clones the element so overlapping plays work. */
export function playSound(id: string | null | undefined, scale = 1): HTMLAudioElement | null {
  try {
    if (!id || isMuted()) return null;
    const base = elements.get(id);
    if (!base) return null;
    const el = base.cloneNode() as HTMLAudioElement;
    el.volume = Math.min(1, getVolume() * scale);
    playing.add(el);
    el.addEventListener('ended', () => playing.delete(el), { once: true });
    el.play().catch(() => {
      /* autoplay blocked before the first user gesture; ignore */
    });
    return el;
  } catch {
    /* audio unavailable in this browser: play nothing rather than throw */
    return null;
  }
}

/** Silences every clip that is still playing. */
export function stopAllSounds(): void {
  for (const el of playing) el.pause();
  playing.clear();
}

let previewEl: HTMLAudioElement | null = null;

/** Plays a clip quietly on this device only. Nothing is sent to the server. */
export function previewSound(id: string): void {
  previewEl?.pause(); // cut the previous preview so only the latest plays
  previewEl = playSound(id, PREVIEW_SCALE);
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
