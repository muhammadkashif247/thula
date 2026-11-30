import type { Card } from '@thulla/shared-types';
import type { Pt } from '../lib/seats';
import PlayingCard from './PlayingCard';

interface Props {
  card: Card;
  at: Pt;
  rot?: number;
  scale?: number;
  opacity?: number;
  delay?: number;
  testId?: string;
}

/** A card positioned on the table box; changing props animates it (CSS transition). */
export default function FlyCard({ card, at, rot = 0, scale = 1, opacity = 1, delay = 0, testId }: Props) {
  return (
    <div
      className="pointer-events-none absolute z-10"
      data-testid={testId}
      style={{
        left: `${at.x}%`,
        top: `${at.y}%`,
        opacity,
        transform: `translate(-50%, -50%) rotate(${rot}deg) scale(${scale})`,
        transition: 'left .5s, top .5s, transform .5s, opacity .45s',
        transitionTimingFunction: 'cubic-bezier(.2,.8,.2,1)',
        transitionDelay: `${delay}ms`,
      }}
    >
      <PlayingCard card={card} size="sm" className="shadow-xl shadow-black/60" />
    </div>
  );
}
