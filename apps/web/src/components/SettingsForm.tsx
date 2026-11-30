import { sendMessage } from '../lib/socket';
import type { Settings } from '@thulla/shared-types';
import { input } from './ui';

const TIMER_OPTIONS = [0, 7, 15, 30, 60];
const TARGET_OPTIONS = [3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 20];

export default function SettingsForm({ settings, disabled }: { settings: Settings; disabled: boolean }) {
  const update = <K extends keyof Settings>(key: K, value: Settings[K]) =>
    sendMessage({ type: 'room:settings', payload: { settings: { ...settings, [key]: value } } });

  const targets = Array.from(new Set([...TARGET_OPTIONS, settings.targetPoints])).sort((a, b) => a - b);

  return (
    <div className="space-y-3 text-sm">
      <label className="flex flex-col gap-1.5 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
        <span>Turn timer</span>
        <select
          className={`${input} py-2 sm:w-auto`}
          disabled={disabled}
          value={settings.turnSeconds}
          onChange={(e) => update('turnSeconds', Number(e.target.value))}
        >
          {TIMER_OPTIONS.map((o) => (
            <option key={o} value={o}>
              {o === 0 ? 'Off' : `${o} seconds`}
            </option>
          ))}
        </select>
      </label>
      <label className="flex flex-col gap-1.5 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
        <span>Points to lose</span>
        <select
          className={`${input} py-2 sm:w-auto`}
          disabled={disabled}
          value={settings.targetPoints}
          onChange={(e) => update('targetPoints', Number(e.target.value))}
        >
          {targets.map((o) => (
            <option key={o} value={o}>
              {o}
            </option>
          ))}
        </select>
      </label>
      <Toggle
        label="Double deck"
        hint="Forced on with 7+ players"
        checked={settings.doubleDeck}
        disabled={disabled}
        onChange={(v) => update('doubleDeck', v)}
      />
      <Toggle
        label="First card wins ties"
        checked={settings.firstCardWins}
        disabled={disabled}
        onChange={(v) => update('firstCardWins', v)}
      />
      <Toggle
        label="Draw rule for all"
        hint="Empty-handed leader draws from waste with 3+ players"
        checked={settings.drawRuleForAll}
        disabled={disabled}
        onChange={(v) => update('drawRuleForAll', v)}
      />
      <Toggle
        label="Adult sounds (18+)"
        checked={settings.adultSounds}
        disabled={disabled}
        onChange={(v) => update('adultSounds', v)}
      />
    </div>
  );
}

function Toggle({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <label className="flex items-start justify-between gap-3">
      <span>
        {label}
        {hint && <span className="block text-xs text-emerald-200/60">{hint}</span>}
      </span>
      <input
        type="checkbox"
        className="mt-0.5 h-5 w-5 shrink-0 accent-amber-400"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
    </label>
  );
}
