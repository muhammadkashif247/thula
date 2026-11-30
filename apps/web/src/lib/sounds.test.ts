import { describe, expect, it } from 'vitest';
import type { SoundDef } from '@thulla/shared-types';
import { visibleSounds } from './sounds';

const list: SoundDef[] = [
  { id: 'a', label: 'A', file: '/sounds/a.mp3', pack: 'classic' },
  { id: 'x', label: 'X (18+)', file: '/sounds/x.mp3', pack: 'adult' },
  { id: 'b', label: 'B', file: '/sounds/b.mp3', pack: 'classic' },
];

describe('visibleSounds', () => {
  it('hides adult clips unless adult sounds are on', () => {
    expect(visibleSounds(list, false).map((s) => s.id)).toEqual(['a', 'b']);
  });

  it('keeps config order and includes adult clips when allowed', () => {
    expect(visibleSounds(list, true).map((s) => s.id)).toEqual(['a', 'x', 'b']);
  });
});
