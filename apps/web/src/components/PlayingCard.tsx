import * as deck from '@letele/playing-cards';
import type { Card } from '@thulla/shared-types';
import type { ComponentType, CSSProperties } from 'react';
import { deckKey, rankLabel, suitName } from '../lib/cards';

export type CardSize = 'xs' | 'sm' | 'md' | 'lg';

const SIZE: Record<CardSize, string> = {
  xs: 'w-5 h-7 rounded-[3px]',
  sm: 'w-11 h-[3.85rem] rounded-md',
  md: 'w-[52px] h-[74px] rounded-lg',
  lg: 'w-16 h-24 rounded-xl',
};

type Svg = ComponentType<{ style?: CSSProperties }>;
const faces = deck as unknown as Record<string, Svg>;
const fill: CSSProperties = { width: '100%', height: '100%', display: 'block' };

/** Face-down card (the deck's blue back). */
export function CardBack({ size = 'sm', className = '' }: { size?: CardSize; className?: string }) {
  const Back = faces.B1;
  return (
    <div className={`shrink-0 overflow-hidden shadow-md shadow-black/50 ring-1 ring-black/30 ${SIZE[size]} ${className}`}>
      <Back style={fill} />
    </div>
  );
}

interface Props {
  card: Card;
  size?: CardSize;
  selected?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  className?: string;
  style?: CSSProperties;
  testId?: string;
}

export default function PlayingCard({ card, size = 'md', selected = false, disabled = false, onClick, className = '', style, testId }: Props) {
  const Face = faces[deckKey(card)];
  const label = `${rankLabel(card.rank)} of ${suitName(card.suit)}`;

  const classes = [
    'relative shrink-0 select-none overflow-hidden bg-white shadow-md shadow-black/50 ring-1 ring-black/25 transition-all duration-200 ease-out',
    SIZE[size],
    selected ? '-translate-y-4 scale-105 ring-2 ring-amber-400 shadow-lg shadow-amber-400/50' : '',
    disabled ? 'brightness-[.55] saturate-50' : '',
    onClick && !disabled ? 'cursor-pointer hover:-translate-y-1 active:scale-95' : '',
    className,
  ].join(' ');

  const face = <Face style={fill} />;

  if (!onClick) {
    return (
      <div className={classes} style={style} role="img" aria-label={label} data-testid={testId}>
        {face}
      </div>
    );
  }
  return (
    <button
      type="button"
      className={classes}
      style={style}
      onClick={onClick}
      disabled={disabled}
      aria-label={label}
      aria-pressed={selected}
      data-testid={testId}
      data-selected={selected}
    >
      {face}
    </button>
  );
}
