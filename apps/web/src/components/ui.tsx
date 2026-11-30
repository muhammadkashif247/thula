import type { ButtonHTMLAttributes, ReactNode } from 'react';

type Variant = 'primary' | 'secondary' | 'danger' | 'ghost';

const VARIANTS: Record<Variant, string> = {
  primary: 'bg-amber-400 text-felt-950 hover:bg-amber-300 font-semibold shadow-md shadow-black/30',
  secondary: 'bg-felt-700 text-emerald-50 hover:bg-felt-700/80 ring-1 ring-emerald-500/40',
  danger: 'bg-rose-600 text-white hover:bg-rose-500',
  ghost: 'bg-transparent text-emerald-200 hover:bg-white/10',
};

export function Button({
  variant = 'secondary',
  className = '',
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
  return (
    <button
      type="button"
      className={`inline-flex items-center justify-center gap-2 rounded-xl px-4 py-2.5 text-sm transition active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-40 ${VARIANTS[variant]} ${className}`}
      {...rest}
    />
  );
}

export const panel = 'rounded-2xl bg-black/25 ring-1 ring-white/10 backdrop-blur-sm p-4';

export const input =
  'w-full rounded-xl bg-felt-950/70 px-3 py-2.5 text-base text-emerald-50 placeholder:text-emerald-200/40 ring-1 ring-emerald-500/30 focus:outline-none focus:ring-2 focus:ring-amber-400 disabled:opacity-50';

export function Badge({ children, tone = 'neutral' }: { children: ReactNode; tone?: 'neutral' | 'danger' | 'gold' }) {
  const tones = {
    neutral: 'bg-white/10 text-emerald-100',
    danger: 'bg-rose-500/30 text-rose-100 ring-1 ring-rose-400/50',
    gold: 'bg-amber-400/20 text-amber-200 ring-1 ring-amber-400/40',
  };
  return (
    <span className={`inline-flex items-center rounded-full px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide ${tones[tone]}`}>
      {children}
    </span>
  );
}
