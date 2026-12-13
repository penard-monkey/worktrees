Derived fixtures, **not live captures**. On 2026-11-19 the owner ran `/login`
in the terminal of a Claude 2.1.329 session that had just finished a turn;
the flow ended on a dialog drawn where the composer usually sits. Only a
screenshot of the chat's "needs your answer in the terminal" card exists
(its rows: a full-width rule, a blank row, `Login`, a blank row, `Logged in
as <email>`, `✔ Login successful. Press Enter to continue`). `/login`,
`/logout` and every account command were NEVER run to capture it: HOME is
shared with the owner's real credentials.

- `continue.txt`: the dialog as the screenshot shows it, plus the row
  worktrees' launch adds: a NAMED Claude (`--name`) draws `──── <name> ─` as
  the screen's last row under every dialog. The width (120) and the name are
  invented, the email is `u@example.com`, and the transcript above (a turn
  ending in a prose question, `✻ Cooked for 23s`) keeps the screenshot's
  shape with neutral words.
- `after.txt`: what Enter leaves, inferred, not measured: the `/login` line
  and its result in the transcript, the composer (`❯ ` between its rules, the
  mode row) back under the name tag.
- `quoted.txt`: the negative. A transcript row that quotes the phrase above a
  LIVE composer; the screen ends on the composer's footer, so it is no dialog.

Survey of the 2.1.329 binary, read as data (`strings`, nothing run):
exactly one dialog ends on `Press Enter to continue` (capital E): the login
result (`Login successful. Press Enter to continue`), and Enter only
dismisses it. A `notice` warning row can follow it (`This login may expire
mid-session…`); that shape was not captured, so it is not read. Left out on
purpose: `Press enter to continue` (lowercase) in the usage-limit-reset
notice and dialog (their rows and footers are unknown here), and the
`Press Enter to retry|resume|restart|send|run|open…` family, which are other
acts, not a bare continue.

**Later versions: read as data, not measured.** On 2026-12-12 the 2.1.340,
2.1.341 and 2.1.346 binaries (`~/.local/share/claude/versions/`, scanned
with a byte search, nothing run) hold NO `Press Enter to continue` in any
case, in UTF-8 or UTF-16, and no `Press enter to continue` either; each
still holds `Login successful. ` with a trailing space, so the rest of the
row is composed elsewhere, and 2.1.341 writes every key hint in lower case
(`../../2.1.341/README.md`). How the dialog looks on those versions is
unknown: `/login` is never run to see it. So the reader compares the phrase
without case and takes a bare `enter to continue` as well, on the last row
or on a row of its own under the result, and to keep the lower-case words
of other dialogs out (the usage-limit notices above, whose Enter may do more
than dismiss) it also requires `Login successful.` on one of the dialog's
rows. `prompt::tests::no_other_claude_screen_reads_as_the_login_result`
reads every screen under `claude-screen/` and finds only `continue.txt`.
