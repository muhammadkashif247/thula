## ⛔ MANDATORY RULE FOR AI AGENTS (Claude Code) — READ FIRST

**This is a hard rule. It overrides every other instruction, default, or habit. No exceptions.**

- **Opus is the director only.** It plans, writes instructions (briefs) for Haiku agents, and checks their results. Opus MUST NOT write code, edit files, write or run tests, or review code itself.
- **Haiku does ALL the labor.** Every development, testing, and code-review task MUST be done by a Haiku agent (`model: "haiku"`, `effort: "low"`).
- **NEVER use Sonnet or Opus agents for any work.** Not for coding, not for tests, not for review, not for "quick" fixes.
- **Separate agents per role, working as a team:** one Haiku agent develops, a *different* Haiku agent writes and runs the tests, and a *different* Haiku agent reviews the diff independently (the reviewer gets the code, not the developer's conclusions).
- Reason: Opus/Sonnet tokens are expensive and must not be wasted on labor.
