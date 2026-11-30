import { useState } from 'react';
import { Button, input, panel } from './ui';

interface Props {
  initial: string;
  error?: string | null;
  submitLabel?: string;
  onSubmit: (name: string) => void;
}

export default function NameForm({ initial, error, submitLabel = 'Join table', onSubmit }: Props) {
  const [name, setName] = useState(initial);
  const trimmed = name.trim();
  const valid = trimmed.length >= 1 && trimmed.length <= 16;

  return (
    <form
      className={`${panel} w-full max-w-sm space-y-3`}
      onSubmit={(e) => {
        e.preventDefault();
        if (valid) onSubmit(trimmed);
      }}
    >
      <label htmlFor="player-name" className="block text-sm text-emerald-200">
        Your name
      </label>
      <input
        id="player-name"
        className={input}
        value={name}
        onChange={(e) => setName(e.target.value)}
        maxLength={16}
        autoFocus
        autoComplete="nickname"
        placeholder="e.g. Rahul"
      />
      {error && <p className="text-sm text-rose-300">{error}</p>}
      <Button type="submit" variant="primary" className="w-full" disabled={!valid}>
        {submitLabel}
      </Button>
    </form>
  );
}
