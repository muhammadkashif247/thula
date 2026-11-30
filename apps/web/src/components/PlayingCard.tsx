import type { Card } from '@thulla/shared-types';
import { isRedSuit, rankLabel, suitName, suitSymbol } from '../lib/cards';

export type CardSize = 'sm' | 'md' | 'lg';

const SIZE: Record<CardSize, string> = {
  sm: 'w-10 h-14 rounded-md text-[10px]',
  md: 'w-[52px] h-[74px] rounded-lg text-xs',
  lg: 'w-16 h-24 rounded-xl text-sm',
};

const CENTRE: Record<CardSize, string> = {
  sm: 'text-base',
  md: 'text-xl',
  lg: 'text-3xl',
};

interface Props {
  card: Card;
  size?: CardSize;
  selected?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  className?: string;
  testId?: string;
}

export default function PlayingCard({ card, size = 'md', selected = false, disabled = false, onClick, className = '', testId }: Props) {
  const red = isRedSuit(card.suit);
  const rank = rankLabel(card.rank);
  const symbol = suitSymbol(card.suit);

  const face = (
    <>
      <div className="flex flex-col items-start leading-none">
        <span className="font-bold">{rank}</span>
        <span>{symbol}</span>
      </div>
      <div className={`self-center leading-none ${CENTRE[size]}`} aria-hidden="true">
        {symbol}
      </div>
      <div className="flex rotate-180 flex-col items-start self-end leading-none">
        <span className="font-bold">{rank}</span>
        <span>{symbol}</span>
      </div>
    </>
  );

  const classes = [
    'relative flex shrink-0 select-none flex-col justify-between bg-gradient-to-b from-white to-slate-100 p-1 font-card shadow-md shadow-black/40 ring-1 ring-black/20 transition-transform duration-150',
    SIZE[size],
    red ? 'text-red-600' : 'text-slate-900',
    selected ? '-translate-y-3 ring-2 ring-amber-400 shadow-lg shadow-amber-400/40' : '',
    disabled ? 'opacity-40 grayscale-[30%]' : '',
    onClick && !disabled ? 'cursor-pointer active:scale-95' : '',
    className,
  ].join(' ');

  if (!onClick) {
    return (
      <div className={classes} aria-label={`${rank} of ${suitName(card.suit)}`} data-testid={testId}>
        {face}
      </div>
    );
  }

  return (
    <button
      type="button"
      className={classes}
      onClick={onClick}
      disabled={disabled}
      aria-label={`${rank} of ${suitName(card.suit)}`}
      aria-pressed={selected}
      data-testid={testId}
      data-selected={selected}
    >
      {face}
    </button>
  );
}
