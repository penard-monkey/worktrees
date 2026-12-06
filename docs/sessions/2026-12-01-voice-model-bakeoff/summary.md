# 2026-12-01 — Voice dictation models: a bake-off on mixed Spanish-English speech (research)

- **Date:** 2026-11-27 to 2026-12-01
- **Place:** `research-voice-model-bakeoff` (a lane briefed by the "Voice chat" workspace chat)
- **Branch:** `research/voice-model-bakeoff`
- **PR:** opened by `(main)`; it carries the write-up, the harness and this archive
- **Release:** none (a research note and a test harness; nothing in the app)
- **Planning files:** none were written

The brief asked for a testing lane, not a feature: measure local
speech-to-text models on dictation that switches between Spanish and English
(Colombian), and write up which one Worktrees should ship for push-to-talk.
Nothing was added to the app.

## What shipped

- **`docs/proposals/voice-dictation-models.md`:** the results, the
  recommendation, the ten decisions David took on 2026-11-27, and what is
  still open. A row in `docs/proposals/index.md`.
- **`scripts/spike/voice-bakeoff/`:** the harness.
  - `sentences.tsv`: 35 sentences, language-tagged, with 65 technical terms.
  - `tts_elevenlabs.py`, `tts_say.py`: synthetic audio.
  - `make_paragraphs.py`: joins sentences into paragraphs that change
    language between sentences.
  - `run.py`: one engine over every audio set (mlx-whisper, whisper.cpp's
    server, Voxtral Realtime through mlx-audio, ElevenLabs Scribe);
    `--split-pauses` cuts a recording at pauses and transcribes the pieces.
  - `score.py`: word error rate, a language lost at a switch, terms kept, speed.
  - `guard.py`: the output guard's rule, replayed over the recorded results.
  - `run_all.sh`, `README.md`.
  - `results/`: what every engine wrote (text and timings, 819 KB with the
    rest of the diff). The audio is not committed.

Headline numbers, all on synthetic voices (105 ElevenLabs recordings, three
voices; errors per 100 words):

| Setup | Single sentences | Paragraphs that change language between sentences |
|---|---|---|
| turbo, whisper.cpp, prompt, cut at pauses (recommended) | 4.4 (3.4 with the echoed label stripped) | 2.6, nothing translated |
| turbo, whisper.cpp, prompt | 4.2 (3.3 stripped) | 5.4, one sentence translated |
| turbo, MLX, prompt | 3.2 | 8.8, 2 of 18 recordings lost a language |
| turbo, whisper.cpp, no prompt | 6.5-7.3 | 14.6, 4 of 18 |
| Voxtral Realtime 4-bit | 4.5 | 1.0 |
| ElevenLabs Scribe (cloud reference) | most accurate in every table | 0.3 |

## Decisions

David's, 2026-11-27 (the write-up's last sections have them in full):

1. Whisper large-v3-turbo, the full 1.62 GB file, through whisper.cpp. Not the
   quantized file: it looped once and scored worse with the prompt.
2. No live text; a moving wave while the key is held. This removes the case
   for Voxtral as a second engine.
3. The model is downloaded on first use, not bundled.
4. The feature is off until the user turns it on.
5. A cloud engine (ElevenLabs) is a later opt-in.
6. David's own recordings come later, and **voice may not leave its beta until
   he has run the bake-off on his own voice.**
7. The prompt is a fixed mixed-language text plus terms the user edits in
   Settings.
8. Silence is detected and the recording cut there after the key is released.
   Hold-to-talk is unchanged.
9. A rejected transcript is transcribed again without the prompt and the user
   is told; if that is rejected too, nothing is inserted.
10. How often that happens is counted: counts only, never text or audio.

Mine: whisper.cpp over MLX because it is one MIT C++ library the app can link
or run, at the same accuracy once the echoed label is stripped. Licences were
checked for every model and runtime (table in the write-up).

## Dead ends / gotchas

- **macOS's built-in voices cannot test this.** `say` voices read the other
  language with their own letter sounds; error rates were 16-30% and nearly
  all of it was the voice. The run was redone on ElevenLabs voices.
- **A false "no ElevenLabs key".** A zsh glob that matched nothing aborted the
  command that looked for it in `~/.zshrc`, and I reported the key missing.
  It is assigned there without `export`, so it has to be loaded per command.
- **Unprompted Whisper translates at switch points** (9 to 11 of 69 mixed
  recordings). A mixed-language prompt mostly stops it.
- **Whisper picks one language per 30-second window.** A language change
  between whole sentences got a sentence translated even with the prompt.
  Cutting at pauses fixes it, and costs nothing on single sentences.
- **whisper.cpp echoes the prompt's label.** It wrote "Vocabulario: " before
  the correct sentence in 13 of 105 recordings; MLX never did. The guard
  strips it. Rewording the prompt without a label is untried.
- **The prompt has a failure mode on bad audio:** a loop, the prompt's own
  words, or a stock subtitle credit. The guard caught 3 in 368 prompted
  transcripts, rejected no correct one, and missed one prompt fragment.
- **A run overwrites `results/<engine>/meta.json`,** which holds the speed
  figures. The paragraph run replaced the single-sentence ones; they were
  restored from git.
- **`score.py` with no `--sets` pools every set,** so the `say-*` runs
  dragged the "all sets" table. Score with explicit sets.
- **Hugging Face's cache reports the turbo weights as 0 bytes on disk** under
  `du`, while the file is 1.6 GB (`ls -L`). It is intact.

## Verification

- Every number in the write-up comes from `results/`, and `score.py` and
  `guard.py` reproduce the tables from it.
- Checked again at close-out, after merging `origin/main`:
  `ONLY=cpp-turbo-prompt-split0.35 ./run_all.sh eleven-will` ran and scored,
  and `guard.py` printed the same counts as the write-up.
- No Rust, TypeScript or app file is touched, so the repository's gates were
  not run.
- Not verified: anything on a real voice.

## The ship gate: rerun on David's own voice

From any checkout of `main` once this is merged.

**What must be installed:** `ffmpeg` on PATH (it is, from Homebrew), and the
bake-off's own folder, `~/.cache/worktrees/worktrees/research-voice-model-bakeoff`
(3.1 GB). `run_all.sh` reads it by that path whatever place it is run from;
`BAKEOFF_HOME` points it elsewhere.

| In that folder | Size | Needed for the own-voice run |
|---|---|---|
| `venv/` (Python 3.12, mlx-whisper, mlx-audio, cmake) | 1.4 GB | yes |
| `whisper.cpp/` (v1.9.6, built, with `models/ggml-large-v3-turbo.bin`, 1.6 GB) | 1.6 GB | yes |
| `audio/` (the 8 synthetic sets, copied from the place) | 97 MB | no; only to rescore or rerun the committed results |
| `logs/`, `*.log` | under 1 MB | no |

Keep the folder until the gate has been run. Deleted, it comes back with the
README's "Set up from nothing" in about 15 minutes: `uv`, a build of
whisper.cpp, and a 1.6 GB download from Hugging Face into
`whisper.cpp/models/`. The MLX comparison (`turbo-prompt`) reads
`~/.cache/huggingface/hub/models--mlx-community--whisper-large-v3-turbo`
(1.6 GB), which was on this Mac before the lane and was left alone.
large-v3, Voxtral and the quantized turbo were deleted after the first runs
and are not needed.

**Steps:**

1. In the checkout, `mkdir -p scripts/spike/voice-bakeoff/audio/david`
   (`audio/` is git-ignored).
2. Record sentences of `sentences.tsv` as spoken to an agent, one file each,
   named by id (`mx01.m4a`, `me03.m4a`, …; any format ffmpeg reads). Not all
   35 are needed.
3. Record at least a few paragraphs that change language between sentences,
   since that is the open concern: `p1.m4a` with `p1.txt` beside it holding
   what was said, the language marked as it changes
   (`[es]Haz el [en]merge [es]cuando pase`).
4. Run and read:

   ```sh
   cd scripts/spike/voice-bakeoff
   B=~/.cache/worktrees/worktrees/research-voice-model-bakeoff
   ONLY=cpp-turbo-prompt-split0.35,cpp-turbo-prompt,cpp-turbo,turbo-prompt ./run_all.sh david
   $B/venv/bin/python score.py --sets david --lost
   $B/venv/bin/python guard.py --sets david --show
   ```

   `cpp-turbo-prompt-split0.35` is the setup the build should match. The pass
   to look for: no sentence where a language was lost, and an error rate near
   the synthetic one (about 3 to 5 per 100 words).
5. Leave `ELEVENLABS_API_KEY` unset unless Scribe is wanted as a reference:
   with it exported, `run_all.sh` uploads the recordings to ElevenLabs.
6. Before committing `results/*/david.jsonl`, restore the speed figures:
   `git checkout -- 'results/*/meta.json'`.

It does not touch the Whisper engine on `127.0.0.1:8765` or its launchd job:
`run.py` starts its own `whisper-server` on a free port and stops it.

## Follow-ups

- The own-voice run above (David).
- Silence detection: a level threshold as in the harness, or whisper.cpp's
  Silero VAD. Neither tried on a real voice.
- The prompt's wording without the "Vocabulario:" label.
- Where the counts of decision 10 are stored; the app's metrics were not looked at.
- Not measured: whether Scribe takes a vocabulary list, and its cost per minute.

## Rules proposed for AGENTS.md (not written; David's call)

- A zsh command that globs a path with no match aborts before running, and
  that reads as "not found". Before reporting a credential or file missing,
  look again with `/usr/bin/grep` on the exact file.
- A harness that writes one `meta.json` per engine loses the earlier run's
  figures on the next run. Key such files by the set, or restore them.
