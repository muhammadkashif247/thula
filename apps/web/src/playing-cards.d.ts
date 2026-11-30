// @letele/playing-cards points "types" at a file it does not publish.
declare module '@letele/playing-cards' {
  import type { ComponentType, CSSProperties } from 'react';
  const cards: Record<string, ComponentType<{ style?: CSSProperties }>>;
  export = cards;
}
