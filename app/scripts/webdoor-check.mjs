// The web edition's own page (webdoor.ts: sign in, make a passkey), which is
// drawn before the app and its stylesheet load, and the browser's sign out.
//
//   node app/scripts/webdoor-check.mjs        # non-zero on failure
//
// Held here: the refusals a phone really gets are said in words that name the
// next step ("Load failed" and "The object is in an invalid state" are
// Safari's own), a host that does not answer gets a card with Try again
// rather than a blank page, and the card's field is 16px (Safari zooms the
// page to a smaller one).
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const read = (f) => fs.readFileSync(fileURLToPath(new URL("../src/" + f, import.meta.url)), "utf8");
const src = read("webdoor.ts");
let bad = 0;
const ok = (c, m) => { if (!c) bad++; console.log((c ? "ok   " : "FAIL ") + m); };

const slice = (head) => {
  const from = src.indexOf(head);
  const to = src.indexOf("\n}\n", from);
  if (from < 0 || to < 0) { ok(false, `webdoor.ts has no ${head}`); process.exit(1); }
  return src.slice(from, to + 3);
};
const js = (await transformWithEsbuild(slice("export function passkeyWords("), "w.ts", { loader: "ts", format: "esm" })).code;
const { passkeyWords } = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
const err = (name, message) => Object.assign(new Error(message), { name });
ok(/already has a passkey.*sign in/.test(passkeyWords(err("InvalidStateError", "The object is in an invalid state."), true)), "a second device on one iCloud Keychain is told to sign in");
ok(/cancelled.*ask the host for a new one/.test(passkeyWords(err("NotAllowedError", "x"), true)), "a cancelled passkey says the link is used up");
ok(/cancelled.*Try again/.test(passkeyWords(err("NotAllowedError", "x"), false)), "a cancelled sign-in says try again");
ok(passkeyWords(new Error("this passkey is not known here"), false) === "this passkey is not known here", "the host's own refusal is unchanged");

ok(/throw new Error\(UNREACHABLE\)/.test(slice("export async function api<")), "no answer at all is UNREACHABLE, not \"Load failed\"");
ok(/await retryCard\(root,/.test(src), "a failed state read draws a card with Try again");
const css = /const CARD_CSS = `([^`]*)`/.exec(src)?.[1] ?? "";
ok(/\.web-card \{[^}]*font: 16px/.test(css) && /\.web-card input, \.web-card button \{[^}]*min-height: 44px[^}]*font: inherit/.test(css), "the card's fields and buttons are 16px and 44px high");
ok(/color-scheme: light dark/.test(css), "the card follows the device's light or dark");

const panel = read("WebAccessPanel.tsx");
const map = read("settingsMap.ts");
// The path the "no passkey yet" card gives is the one Settings has: Web access
// is on the Remote page, from Advanced on (Beginner hides it).
ok(/open Settings, choose Advanced, then Remote → Web access → Add a passkey/.test(slice("function signInCard("))
  && /id: "web-access", page: "remote", tier: "advanced", label: "Web access"/.test(map), "the no-passkey card names Settings, Advanced, Remote, Web access");
ok(/await api\("signout"\);\s*window\.location\.reload\(\);/.test(panel), "Sign out ends this browser's session and returns to the card");
ok(/id: "web-session", page: "remote", tier: "beginner",[^\n]*needsBrowser: true/.test(map), "This browser is on Remote in every mode, in a browser only");
process.exit(bad ? 1 : 0);
