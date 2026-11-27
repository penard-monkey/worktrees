---
title: Voice dictation models
---

# Voice dictation models: a bake-off on mixed Spanish-English speech

**Research note, 2026-11-27. Provisional: the audio is not the audio the brief
asked for.** Nothing is built and nothing here is in the app. The harness is
`scripts/spike/voice-bakeoff/`; its README says how to rerun it and how to add
recordings.

The question: which local speech-to-text model should Worktrees ship for
push-to-talk dictation, when the speaker switches between Spanish and English
inside a sentence, and is Voxtral Realtime's live text worth a second engine?

## Read this first: what the numbers are worth

The plan was synthetic speech from ElevenLabs' multilingual voices. **No
ElevenLabs key was found** (not in the lane's environment, not in `~/.zshrc`,
`~/.zshenv`, `~/.zprofile`, `~/.profile` or `~/.bashrc`), the question was sent
to the workspace chat, and no answer came while the lane ran. So nothing was
sent to ElevenLabs, and ElevenLabs Scribe was not run.

Every engine did run, on a fallback: the 35 sentences spoken by two voices
built into macOS, Paulina (Mexican Spanish) and Samantha (US English). Those
voices do not switch language. Paulina reads "Write the tests first" with
Spanish letter sounds; Samantha reads "mañana lo retomamos" as English. So:

- **Absolute error rates are far too high** and say little about a real
  bilingual speaker. Paulina's English-only sentences score 42-55% word error
  on every engine; the same engines score 0-5% on Samantha's.
- **Comparisons between engines hold**, because every engine heard the same
  files. Speed, memory, load time and download size do not depend on the voice
  at all.
- **The switch-point count mostly measures the voice.** Nearly every "lost"
  minority phrase below was mangled because it was mispronounced. The count is
  still a fair ranking of how well each engine recovers from that.

The recommendation is therefore a provisional one, and the first decision
below is how to get proper audio. Rerunning everything on new audio is one
command and about 35 minutes.

## What was run

35 sentences (`sentences.tsv`): 6 Spanish only, 6 English only, 9 Spanish with
English terms, 7 English with a Spanish clause, 7 that switch more than once.
They carry 65 technical terms (worktree, pull request, rebase, Claude, Codex,
Kimi, file names, a few numbers). Two voices, 70 recordings.

| Name below | Model | Runtime | Licence |
|---|---|---|---|
| turbo | Whisper large-v3-turbo (`mlx-community/whisper-large-v3-turbo`) | mlx-whisper 0.4.3 | MIT (model, runtime) |
| large-v3 | Whisper large-v3 (`mlx-community/whisper-large-v3-mlx`) | mlx-whisper 0.4.3 | MIT |
| cpp-turbo | the same turbo model, `ggml-large-v3-turbo.bin` | whisper.cpp 1.9.6, Metal | MIT |
| cpp-turbo-q5 | turbo quantized, `ggml-large-v3-turbo-q5_0.bin` | whisper.cpp 1.9.6, Metal | MIT |
| voxtral-4bit | Voxtral Mini 4B Realtime 2602, 4-bit (`mlx-community/…-4bit`) | mlx-audio 0.6.8, streaming session | Apache 2.0 (model), MIT (mlx-audio) |
| voxtral-fp16 | the same, 16-bit floats (`mlx-community/…-fp16`) | mlx-audio 0.6.8 | Apache 2.0, MIT |

`-prompt` means Whisper was given a short initial prompt that itself mixes the
two languages and lists project vocabulary (the text is `PROMPT` in `run.py`).
`-force-es` / `-force-en` are labelled variants with the language fixed;
everything else detects it. `voxtral-4bit-2400` uses a 2400 ms transcription
delay instead of the recommended 480 ms. Voxtral takes no prompt.

The Voxtral port is the community one inside mlx-audio (Blaizzy/mlx-audio), on
weights converted by mlx-community. Mistral's own card names vLLM as the only
supported runtime, so this port is not Mistral's.

Machine: Apple M5 Max, 128 GB, macOS 27.2. Other lanes were using the same
machine, so timings carry some noise.

## Accuracy

Word error rate, percent, lower is better. Lowercased, punctuation removed,
accents kept (the second column folds them). Numbers count as right in words
or digits, a file name as spoken or written, and a short list of spellings is
equal (`work tree` = `worktree`); the README has the rules. "Minority" is the
language with fewer words in a mixed sentence; a sentence is "lost" when half
or more of those words came out wrong.

Both voices together, 70 recordings:

| engine | WER | accents folded | es only | en only | mixed | minority words wrong | minority lost | terms kept |
|---|---|---|---|---|---|---|---|---|
| large-v3-prompt | 15.7 | 14.6 | 11.0 | 20.8 | 15.5 | 14.2 | 5/46 | 115/130 |
| turbo-prompt-force-es | 17.4 | 16.5 | 9.9 | 21.9 | 18.1 | 18.9 | 8/46 | 113/130 |
| cpp-turbo-prompt | 19.3 | 18.4 | 11.6 | 25.3 | 19.7 | 21.3 | 10/46 | 111/130 |
| cpp-turbo-q5-prompt | 19.8 | 19.0 | 9.3 | 24.2 | 21.3 | 21.7 | 9/46 | 110/130 |
| turbo-force-es | 21.2 | 20.4 | 11.6 | 30.9 | 21.2 | 23.2 | 11/46 | 96/130 |
| turbo | 22.6 | 21.8 | 15.7 | 23.0 | 24.1 | 26.8 | 13/46 | 96/130 |
| cpp-turbo-q5 | 23.3 | 22.6 | 13.4 | 25.8 | 25.0 | 26.4 | 11/46 | 95/130 |
| cpp-turbo | 23.4 | 22.5 | 13.4 | 24.2 | 25.8 | 26.4 | 12/46 | 92/130 |
| turbo-prompt | 23.6 | 22.8 | 11.6 | 54.5 | 18.7 | 19.7 | 9/46 | 114/130 |
| turbo-force-en | 23.8 | 22.9 | 14.0 | 16.3 | 28.2 | 25.6 | 13/46 | 104/130 |
| large-v3 | 24.3 | 23.2 | 17.4 | 28.1 | 25.0 | 27.8 | 16/46 | 95/130 |
| voxtral-4bit-2400 | 28.1 | 27.0 | 18.6 | 20.8 | 32.3 | 28.3 | 15/46 | 93/130 |
| voxtral-4bit | 29.8 | 28.6 | 22.7 | 29.2 | 31.8 | 31.9 | 17/46 | 90/130 |
| voxtral-fp16 | 30.4 | 29.9 | 29.1 | 27.0 | 31.6 | 33.1 | 17/46 | 90/130 |

The Spanish voice alone (35 recordings), which is the nearer of the two to a
Spanish speaker who drops English terms in:

| engine | WER | es only | en only | mixed | es frame | en frame | multi | minority lost | terms kept |
|---|---|---|---|---|---|---|---|---|---|
| turbo-prompt-force-es | 13.6 | 0.0 | 43.8 | 9.2 | 4.6 | 10.1 | 13.7 | 3/23 | 58/65 |
| large-v3-prompt | 14.8 | 1.2 | 41.6 | 11.2 | 3.1 | 11.1 | 20.5 | 3/23 | 54/65 |
| cpp-turbo-prompt | 16.7 | 0.0 | 48.3 | 12.7 | 6.9 | 15.2 | 17.1 | 4/23 | 55/65 |
| cpp-turbo-q5-prompt | 16.7 | 0.0 | 46.1 | 13.3 | 6.9 | 19.2 | 15.4 | 4/23 | 55/65 |
| turbo | 16.7 | 0.0 | 46.1 | 13.3 | 7.6 | 14.1 | 18.8 | 4/23 | 46/65 |
| cpp-turbo | 18.6 | 0.0 | 43.8 | 16.7 | 7.6 | 18.2 | 25.6 | 4/23 | 45/65 |
| cpp-turbo-q5 | 19.2 | 0.0 | 47.2 | 16.7 | 7.6 | 18.2 | 25.6 | 4/23 | 46/65 |
| large-v3 | 19.9 | 1.2 | 55.1 | 15.6 | 9.9 | 13.1 | 23.9 | 5/23 | 46/65 |
| voxtral-fp16 | 22.6 | 1.2 | 51.7 | 20.5 | 15.3 | 20.2 | 26.5 | 7/23 | 43/65 |
| voxtral-4bit | 23.9 | 3.5 | 56.2 | 20.7 | 16.0 | 21.2 | 25.6 | 6/23 | 44/65 |
| turbo-prompt | 24.7 | 0.0 | 109.0 | 9.2 | 4.6 | 10.1 | 13.7 | 3/23 | 58/65 |

(`turbo-prompt`'s 109% is one runaway sentence, described below. The full
tables for each voice come from `python score.py`.)

What the tables say, as far as this audio can:

1. **The vocabulary prompt is the largest single effect.** On mixed sentences it cut word error by
   15% (quantized turbo) to 38% (large-v3) of its unprompted value, and
   took terms kept from about 95 of 130 to 110-115. Without it turbo writes
   `Kimmy`, `cloud de ahí` and `make link`; with it, `Kimi`, `Claude ahí` and
   `make lint`.
2. **Full large-v3 is only better with the prompt.** Unprompted it is no
   better than turbo here (24.3 against 22.6). Prompted it is the best row
   (15.7 against 19-20 for prompted turbo through whisper.cpp), and loses the
   fewest minority phrases (5 of 46 against 9-10).
3. **whisper.cpp matches MLX, and 5-bit quantization costs nothing visible.**
   `cpp-turbo`, `cpp-turbo-q5` and MLX `turbo` are within a point of each
   other with and without the prompt. Differences that small are inside this
   test's noise.
4. **Voxtral Realtime is behind Whisper in every group**, by 5-10 points
   overall, and keeps the fewest terms. A longer delay (2400 ms) helped the
   single-language sentences and not the mixed ones.

## At the switch points

Counted by reading `python score.py --lost` for the main engines:

- **Translated: none seen with automatic language detection**, among the lost
  sentences of the main engines.
- **Translated when English is forced: 4 of the 23 mixed sentences** on the
  Spanish voice. Whisper took the English language token as a request to
  translate whole Spanish-framed sentences.
- **Forcing Spanish does the reverse, unless the prompt is there.** On the
  English voice, whose English is clean, unprompted turbo forced to Spanish
  wrote `No te toucha el Release Workflow. Solo quiero el fixo para el
  Settings dialoguario.` for "Don't touch the release workflow, I only want
  the fix for the settings dialog", turned "the function" into `la función`,
  and dropped the English opening of `me02`. With the mixed prompt and Spanish
  forced, all six English sentences came out exact.
- **Dropped:** one sentence. Every turbo variant wrote nothing for the English
  opening of `me06` on the Spanish voice.
- **Mangled:** all the rest, and in this audio that is the voice
  mispronouncing the other language, not the engine failing at a clean switch.
- **Detection follows the accent, not the words.** Turbo labelled all 23 mixed
  sentences Spanish on the Spanish voice and all 23 English on the English
  voice, whichever language framed the sentence. Despite the single label it
  wrote both languages in the output.

Side by side (Spanish voice):

| reference | engine | wrote |
|---|---|---|
| Crea un worktree nuevo para el branch fix chat scroll y arranca Claude ahí. | turbo | Crea un worktree nuevo para el branch fix chat scroll y arranca cloud de ahí. |
| | turbo-prompt | Crea un worktree nuevo para el branch fix chat scroll y arranca Claude ahí. |
| | turbo-force-en | Create a new worktree for the branch Fix Chat Scroll and start clouding there. |
| | voxtral-4bit | Crea un Borg 3 nuevo para el Branch Fix Chat Scroll y arranca Cloud AI. |
| El test de serve bin está fallando en Linux, revisa el log y dime qué pasó. | turbo-force-en | The server bin test is failing in Linux. Revise the log and tell me what happened. |
| Hazle rebase a la rama contra main y después corre make test y make lint. | cpp-turbo-q5 | Hazle rebase a la rama contra main y después corre make test y make link. |
| | cpp-turbo-q5-prompt | Hazle rebase a la rama contra main y después corre make test y make lint. |
| | large-v3 | Hazle rebase a la rama contra main y después corre maquetest y maquelint. |
| | voxtral-4bit | Asli rebasé a la rama contra Main y después corre Maquetest y Maquelint. |
| Open the settings file and, antes de cambiar algo, show me the current values. | every Whisper variant | Open the settings file and, antes de cambiar algo, show me the current values. |
| | voxtral-4bit | Open Day Settings Finance, antes de cambiar algo, Show Me the Current Values. |
| Write the tests first, y después sí implementamos la función. | turbo, turbo-prompt, cpp-turbo-q5-prompt | y después si implementamos la función. |
| | large-v3-prompt | Ahorita de test first, y después si implementamos la función. |

### The prompt has a failure mode

One recording (the Spanish voice reading the English sentence `en03`, close to
unintelligible) broke every prompted variant, each in its own way:

| engine | wrote |
|---|---|
| turbo (no prompt) | Uri te ajo, sumari of wat chanjed and purirat te top of te chanjelog. |
| turbo-prompt | Bacch, Thx, ff, thf, thf, thf, thf, … (a loop; 3.4 s instead of 0.2 s) |
| cpp-turbo-prompt | Vocabulario: worktree, branch, move, and move. |
| large-v3-prompt | Subtitles by the Amara.org community |

With a prompt, audio Whisper cannot make sense of comes back as the prompt's
own words, a stock subtitle credit, or a loop. Unprompted it wrote nonsense
that at least resembles the sound. One case in 70, on audio worse than a person
would produce, but it is the failure a user would notice most: text they did
not say. A shipped prompt needs a guard (reject output that repeats the
prompt, or that repeats itself; fall back to an unprompted pass).

## Technical terms

Terms kept, of 130: large-v3-prompt 115, turbo-prompt 114, cpp-turbo-prompt
111, cpp-turbo-q5-prompt 110; unprompted Whisper 92-96; Voxtral 90-93.

- The prompt fixed names: `Claude`, `Codex`, `Kimi`, `pull request`,
  `worktree` are mostly right with it and often wrong without (`Kimmy`,
  `cloud`, `pool request`, `work tree`).
- No engine fixed `commit` after `último` (`comitado`, `con mito`), `git log`
  or `resize handler` in this audio.
- Whisper writes file names as files unasked: `dispatch.rs`, `store.rs`.
- Casing is unstable (`Feature Flag`, `DIFF`, `README`, `Code Review`). The
  score ignores case; an agent reading the text will not care, a person
  reading the composer might.

## Speed and size

Model warm, audio already decoded. For Whisper the clock is the whole
transcription call, since it starts when the key is released. Voxtral was fed
80 ms of audio every 80 ms, as a microphone would; its clock starts when the
last sample is handed over.

| engine | end of audio to final text: median / p90 / max, s | first text after speech starts, s | load, s | memory, GB | download, GB |
|---|---|---|---|---|---|
| turbo (MLX) | 0.18 / 0.19 / 0.24 | – | 0.9 | 3.1 | 1.61 |
| large-v3 (MLX) | 0.32 / 0.36 / 0.43 | – | 1.2 | 5.0 | 3.08 |
| cpp-turbo | 0.41 / 0.46 / 0.50 | – | 0.5 | 1.9 | 1.62 |
| cpp-turbo-q5 | 0.43 / 0.45 / 0.48 | – | 0.2 | 0.9 | 0.57 |
| voxtral-4bit, 480 ms delay | 0.37 / 0.39 / 0.45 | 1.14 | 0.5 | 5.3 (see note) | 3.15 |
| voxtral-4bit, 2400 ms delay | 0.89 / 0.96 / 1.74 | 2.99 | 0.5 | 5.5 | 3.15 |
| voxtral-fp16 | 3.26 / 6.71 / 10.19 | 2.40 | 1.3 | 11.9 | 8.89 |

- The recordings are 4 to 7 seconds long.
- The prompt adds nothing measurable to the median (0.18 s with and without).
- **Load** is a fresh process with the weights already in the file cache. The
  first transcription after it is slower: 0.3-0.6 s for Whisper. A load from a
  truly cold disk was not measured (it needs the file cache purged, which
  needs root).
- **Memory** is macOS's physical footprint of the process for the Whisper
  rows. For Voxtral the footprint read 24-32 GB, because MLX keeps freed
  buffers in a cache the harness did not cap; the figure shown is MLX's own
  peak. A shipped engine would cap that cache, and what it then costs was not
  measured.
- **Voxtral fp16 does not keep up with speech on this Mac.** It decodes about
  14 tokens a second and the model needs 12.5 plus the encoder, so text falls
  behind while you talk (0.6-1.2 s behind in these clips, growing with length)
  and the last words arrive seconds after you stop. The 4-bit weights decode
  about 67 tokens a second and stay level with the microphone.
- Voxtral's first words appear about 1.1 s after speech starts, and the final
  text 0.37 s after it ends. Whisper turbo's final text arrives 0.18-0.43 s
  after the end. So for push-to-talk, **Voxtral is not faster to the finished
  text**; what it adds is words appearing while you speak.

## Recommendation (provisional)

**Ship Whisper large-v3-turbo through whisper.cpp, quantized (q5_0), with a
vocabulary prompt and a guard on it.** On this audio it is as accurate as the
unquantized model and as the MLX runtime, it is a 0.57 GB download against
1.6, it holds 0.9 GB of memory against 1.9-3.1, its text is ready 0.43 s after
the key is released, it needs no Python, and model and runtime are MIT.

**Do not add Voxtral Realtime as a second engine now.** It was less accurate
than Whisper in every group, it kept the fewest technical terms and cannot be
given a vocabulary, the weights that run in real time are 3.15 GB and about
5 GB in memory, and the port measured here is Python on MLX, which is not the
shipping route. Its one advantage is live text. If live text matters, the
cheaper experiment is Whisper turbo re-run on the growing recording every
second or so: at 0.2-0.4 s per pass it is affordable, and it was not measured
here.

**Keep large-v3 in mind.** With the prompt it was the most accurate row and
lost the fewest switch points. It costs 3.1 GB on disk, 5 GB of memory and
about twice the time, and it was not run through whisper.cpp. Whether its lead
survives real speech is the thing proper audio should settle.

Two smaller findings to carry into a design:

- **Never force English, and never force Spanish without the mixed prompt.**
  A forced language is read as a request to translate into it. Spanish forced
  together with the prompt was the best turbo row (17.4 overall) and did not
  translate, but two synthetic voices are not enough to choose it over
  detection.
- **The prompt is where a project's vocabulary goes.** Its content (branch
  names, harness names, file names of the open place) could come from the
  place itself.

## What could not be measured, and why

- **ElevenLabs voices and ElevenLabs Scribe:** no key found, no answer in
  time. Nothing was sent.
- **Real speech, and the person's own voice:** none recorded. This is the
  largest gap: every accuracy figure above is on voices that cannot
  code-switch.
- **Whether automatic detection ever translates a clean switch:** the fallback
  voices never produced one.
- **Cold-disk load time:** needs the file cache purged (root).
- **large-v3 through whisper.cpp**, and whisper.cpp on a Mac smaller than an
  M5 Max: not run.
- **Voxtral outside MLX** (the C and Rust ports that would be the shipping
  route): not run, so its Rust-side speed and memory are unknown.
- **Voxtral's memory with MLX's cache capped**, long dictation (over 30 s,
  where Whisper works in windows), background noise, and a laptop microphone.

## Decisions for the person

1. **How to get proper audio.** Either say where an ElevenLabs key lives (or
   export `ELEVENLABS_API_KEY` for this place), or record the sentences
   yourself, or both. Your own voice is the better test: 35 short recordings
   named by sentence id in `scripts/spike/voice-bakeoff/audio/<name>/`, then
   `./run_all.sh <name>` (the README has the steps).
2. **Turbo or full large-v3**, once that audio exists: 0.57 GB and 0.9 GB of
   memory against 3.1 GB and 5 GB, for whatever accuracy gap remains.
3. **Whether to ship a vocabulary prompt**, given it helps most and can, on
   bad audio, write words that were never said. And where its vocabulary comes
   from.
4. **Detect the language or fix it to Spanish.**
5. **Whether live text while speaking is wanted at all.** If yes, try Whisper
   re-run on partial audio before a second engine.
6. **Bundle the model or download it on first use** (0.57 GB quantized).
