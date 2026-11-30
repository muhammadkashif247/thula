/** The only emojis a player can send as a reaction. Mirrors the server allow-list. */
export const REACTION_EMOJIS = ['😂', '🔥', '😡', '👏', '🤣', '😭', '🙏', '💀', '🥳', '👀', '😎', '🤡'] as const;

export type ReactionEmoji = (typeof REACTION_EMOJIS)[number];
