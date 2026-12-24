/** Names for Settings → Profiles' list. No imports: `profiles-check.mjs`
 *  loads this file as a `data:` module. */

const key = (s: string) => s.trim().toLowerCase();

/** The name a new profile starts with: `New profile`, else the lowest
 *  `New profile N` (N ≥ 2) no listed profile has. Two rows both called
 *  "New profile" looked like one entry drawn twice (the owner, 2026-12-23). */
export function freshProfileName(taken: string[]): string {
  const have = new Set(taken.map(key));
  const base = "New profile";
  if (!have.has(key(base))) return base;
  for (let n = 2; ; n++) {
    const name = `${base} ${n}`;
    if (!have.has(key(name))) return name;
  }
}
