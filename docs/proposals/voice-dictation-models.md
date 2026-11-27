---
title: Voice dictation models
---

# Voice dictation models: a bake-off on mixed Spanish-English speech

**Research note, 2026-11-27. Nothing is built and nothing here is in the
app.** The harness is `scripts/spike/voice-bakeoff/`; its README says how to
rerun it and how to add recordings.

The question: which local speech-to-text model should Worktrees ship for
push-to-talk dictation, when the speaker switches between Spanish and English
inside a sentence, and is Voxtral Realtime's live text worth a second engine?

## Summary

- **Ship Whisper large-v3-turbo through whisper.cpp, with a vocabulary
  prompt.** Prompted turbo made 3-4 errors per 100 words on mixed speech,
  against 6.5-7.3 without the prompt.
- **Without the prompt, Whisper translates.** Left alone it turned "Can you
  check the logs" into "¿Puedes ver los logs?" in 9 to 11 of 69 mixed
  recordings. The mixed-language prompt cut that to 1-3.
- **Full large-v3 is not worth its size.** With the prompt it was no more
  accurate than turbo (4.2% against 3.2%) and it dropped whole clauses twice.
- **Voxtral Realtime is accurate enough to consider**: 4.5% with no prompt,
  better than unprompted Whisper, and it translated least of the unprompted
  engines. It is not faster to the finished text, it is 3.15 GB, and it cannot
  be given a vocabulary. Whether to add it depends on whether words appearing
  while you speak are wanted.
- **A language change between sentences is harder for Whisper than one
  inside a sentence.** On paragraphs that alternate whole sentences, prompted
  turbo through whisper.cpp made 5.4 errors per 100 words and translated one
  English sentence into Spanish. Cutting the recording at pauses and
  transcribing each piece on its own brought that to 2.6 with nothing
  translated. Voxtral (1.0) and Scribe (0.3) needed no such help.
- **Decided on 2026-11-27** (see the last section): full-size turbo, a model
  downloaded on first use, a feature the user turns on, a moving wave while
  recording instead of live text, and a cloud engine as a later opt-in.
- **All of this is on synthetic voices.** Real speech, and the person's own
  voice, were not measured.

## What was run

35 sentences (`sentences.tsv`) of the kind dictated to a coding agent: 6
Spanish only, 6 English only, 9 Spanish with English terms, 7 English with a
Spanish clause, 7 that switch more than once. They carry 65 technical terms
(worktree, pull request, rebase, Claude, Codex, Kimi, file names, a few
numbers).

Audio: ElevenLabs text-to-speech, model `eleven_multilingual_v2`, three voices
from the account: Horacio and Lúminā (Colombian Spanish) and Will (American
English). 105 recordings, 3 to 8 seconds each. Only the sentence text was sent.

| Name below | Model | Runtime | Licence |
|---|---|---|---|
| turbo | Whisper large-v3-turbo (`mlx-community/whisper-large-v3-turbo`) | mlx-whisper 0.4.3 | MIT (model, runtime) |
| large-v3 | Whisper large-v3 (`mlx-community/whisper-large-v3-mlx`) | mlx-whisper 0.4.3 | MIT |
| cpp-turbo | the same turbo model, `ggml-large-v3-turbo.bin` | whisper.cpp 1.9.6, Metal | MIT |
| cpp-turbo-q5 | turbo quantized, `ggml-large-v3-turbo-q5_0.bin` | whisper.cpp 1.9.6, Metal | MIT |
| voxtral-4bit | Voxtral Mini 4B Realtime 2602, 4-bit (`mlx-community/…-4bit`) | mlx-audio 0.6.8, streaming session | Apache 2.0 (model), MIT (mlx-audio) |
| voxtral-fp16 | the same, 16-bit floats (`mlx-community/…-fp16`) | mlx-audio 0.6.8 | Apache 2.0, MIT |
| scribe | ElevenLabs Scribe v2 (`scribe_v2`) | cloud, as a reference point only | commercial service |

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
accents kept. Numbers count as right in words or digits, a file name as spoken
or written, and a short list of spellings is equal (`work tree` = `worktree`);
the README has the rules. "A language lost" counts mixed recordings where half
or more of one language's words came out wrong.

All three voices, 105 recordings (69 of them mixed):

| engine | WER | es only | en only | mixed | es frame | en frame | multi | a language lost | terms kept |
|---|---|---|---|---|---|---|---|---|---|
| scribe (cloud) | 1.1 | 0.0 | 0.0 | 1.6 | 3.1 | 0.7 | 0.9 | 0/69 | 189/195 |
| turbo-prompt | 3.2 | 0.0 | 0.0 | 4.8 | 5.3 | 1.0 | 7.4 | 3/69 | 181/195 |
| turbo-prompt-force-es | 3.2 | 0.0 | 0.0 | 4.8 | 5.3 | 1.0 | 7.4 | 3/69 | 181/195 |
| voxtral-fp16 | 3.6 | 0.4 | 1.1 | 5.1 | 5.6 | 1.7 | 7.4 | 2/69 | 170/195 |
| voxtral-4bit-2400 | 3.8 | 1.2 | 1.1 | 5.2 | 4.3 | 0.7 | 10.0 | 3/69 | 169/195 |
| cpp-turbo-prompt | 4.2 | 0.8 | 2.6 | 5.4 | 5.3 | 5.1 | 5.7 | 1/69 | 182/195 |
| large-v3-prompt | 4.2 | 0.8 | 0.0 | 6.1 | 2.8 | 4.4 | 11.4 | 5/69 | 185/195 |
| voxtral-4bit | 4.5 | 1.2 | 1.1 | 6.1 | 6.4 | 2.0 | 9.4 | 4/69 | 167/195 |
| large-v3 | 6.1 | 0.8 | 0.0 | 8.9 | 4.8 | 8.1 | 14.2 | 9/69 | 168/195 |
| turbo | 6.5 | 0.0 | 0.4 | 9.7 | 7.4 | 10.1 | 12.0 | 11/69 | 157/195 |
| cpp-turbo-q5 | 7.1 | 0.0 | 3.4 | 9.8 | 6.4 | 7.4 | 15.7 | 9/69 | 160/195 |
| cpp-turbo | 7.3 | 0.0 | 2.6 | 10.3 | 5.9 | 10.8 | 14.8 | 9/69 | 158/195 |
| cpp-turbo-q5-prompt | 9.1 | 0.4 | 3.0 | 12.8 | 23.2 | 5.1 | 7.7 | 3/69 | 177/195 |
| turbo-force-es | 10.0 | 0.0 | 17.2 | 10.7 | 7.4 | 10.1 | 14.8 | 12/69 | 155/195 |
| turbo-force-en | 14.2 | 27.5 | 0.4 | 14.4 | 32.8 | 0.7 | 5.4 | 11/69 | 163/195 |

`cpp-turbo-q5-prompt`'s 9.1 is one runaway recording (below); without it the
row is 4.7.

Word error rate by voice, main engines:

| engine | Horacio (es-CO) | Lúminā (es-CO) | Will (en-US) |
|---|---|---|---|
| scribe | 1.9 | 1.0 | 0.4 |
| turbo-prompt | 3.6 | 2.9 | 3.1 |
| cpp-turbo-prompt | 4.0 | 3.3 | 5.2 |
| cpp-turbo-q5-prompt | 4.0 | 4.8 | 18.4 |
| large-v3-prompt | 3.4 | 2.7 | 6.5 |
| voxtral-4bit | 5.7 | 2.5 | 5.2 |
| turbo | 4.4 | 6.9 | 8.2 |

What the tables say:

1. **Single-language speech is solved by every engine**: 0-3% everywhere.
   All the difference is in the mixed sentences.
2. **The prompt halves Whisper's error on mixed speech** (turbo 9.7 to 4.8,
   whisper.cpp turbo 10.3 to 5.4) and keeps about 24 more of the 195 terms.
3. **large-v3 does not beat turbo.** Unprompted they are level (6.1 against
   6.5); prompted, turbo is ahead (3.2 against 4.2).
4. **whisper.cpp is about a point behind MLX** on the same model with the
   prompt (4.2 against 3.2), which is 15 words in 1,566. Quantization made no
   difference without the prompt (7.1 against 7.3).
5. **Voxtral, with no prompt at all, sits with prompted Whisper** (3.6-4.5).
   The 4-bit weights cost under a point against fp16.
6. **Scribe is the ceiling**: 1.1%, and it lost no language in any recording.
   The local engines have room above them.

## At the switch points

Every recording where a language was lost, read by hand and sorted:

| engine | translated | dropped | run together or misnamed | invented | total of 69 |
|---|---|---|---|---|---|
| turbo | 8 | – | 3 | – | 11 |
| cpp-turbo | 7 | – | 2 | – | 9 |
| cpp-turbo-q5 | 7 | – | 2 | – | 9 |
| large-v3 | 8 | – | 1 | – | 9 |
| large-v3-prompt | 3 | 2 | – | – | 5 |
| voxtral-4bit | 2 | – | 2 | – | 4 |
| turbo-prompt | 3 | – | – | – | 3 |
| cpp-turbo-q5-prompt | 2 | – | – | 1 | 3 |
| voxtral-4bit-2400 | 3 | – | – | – | 3 |
| voxtral-fp16 | 1 | – | 1 | – | 2 |
| cpp-turbo-prompt | 1 | – | – | – | 1 |
| scribe | – | – | – | – | 0 |

- **Translation is Whisper's failure at a switch, and it goes both ways.**
  Unprompted turbo wrote an English opening in Spanish (`me03`, `me05`), and
  unprompted large-v3 wrote a whole mostly-Spanish sentence in English
  (`mm04`). The words are a fair translation, which is what makes it
  dangerous: the text reads well and is not what was said.
- **The mixed prompt removes most of it**, from 7-8 recordings to 1-3.
- **One sentence defeats every local engine.** `mm03` has two short English
  islands in a Spanish frame ("El problema *is that the token expires*,
  entonces el cliente *needs to reconnect* cada cinco minutos"). Whisper with
  and without the prompt, and Voxtral, all wrote them in Spanish on at least
  one voice. Scribe wrote them as spoken. All the translations left after
  prompting are this sentence.
- **large-v3 with the prompt dropped clauses**: on the English voice it wrote
  only "That's weird." for `mm07` and only "Can you check the logs?" for
  `me03`, leaving out the rest of each.
- **"Run together or misnamed"** is `BranchFix`, `MakeTest`, `AgentSend` and
  `Cloud` for Claude. An agent would likely read through the first three.
- **Detection is by sound, not by frame.** Whisper labelled the same 21 of
  the 23 mixed sentences Spanish and the same 2 English for all three voices,
  including the American one. It still writes both languages under one label,
  when it does not translate.
- **Forcing a language makes it worse.** Forced English translated Spanish
  (27.5% error on the Spanish-only sentences); forced Spanish translated
  English (17.2% on the English-only ones). With the mixed prompt, forcing
  Spanish changed nothing: the two rows are identical.

Side by side (the American voice):

| reference | engine | wrote |
|---|---|---|
| I think the bug is in the resize handler, o sea, cuando la ventana se hace más pequeña. | turbo | Creo que el bug está en el rechazo de la ventana. O sea, cuando la ventana se hace más pequeña. |
| | turbo-prompt | I think the bug is in the resize handler, o sea, cuando la ventana se hace más pequeña. |
| | voxtral-4bit | I think the bog is in the resize handler. O sea, cuando la ventana se hace más pequeña. |
| Dile a Kimi que revise el diff, and ask Codex for a second opinion, pero no hagan merge todavía. | large-v3 | Tell Kimi to check the DIF and ask Codex for a second opinion, but don't merge yet. |
| | turbo-prompt | Dile a Kimi que revise el DIF and ask Codex for a second opinion, pero no hagan merge todavía. |
| | voxtral-4bit | Dile a Kimi que revise el DIF. And ask Codex for a second opinion, pero no hagan merge todavía. |
| El problema is that the token expires, entonces el cliente needs to reconnect cada cinco minutos. | turbo-prompt | El problema es que el token expires, entonces el cliente necesita reconectar cada cinco minutos. |
| | large-v3-prompt | El problema es que el token se expira. Entonces el cliente necesita reconectarse cada cinco minutos. |
| | voxtral-4bit | El problema es que el token expira. Entonces el cliente necesita conectar cada cinco minutos. |
| | scribe | El problema is that the token expires. Entonces el cliente needs to reconnect cada cinco minutos |
| Crea un worktree nuevo para el branch fix chat scroll y arranca Claude ahí. | turbo | Crea un WorkTree nuevo para el BranchFix Chat Scroll y arranca Cloud ahí. |
| | turbo-prompt | Crea un worktree nuevo para el BranchFix Chat Scroll y arranca Claude ahí. |
| | voxtral-4bit | Crea un Worktree nuevo para el Branch Fix Chat Scroll y arranca Cloud AI. |

### The prompt has a failure mode

In one recording of 105 (`mx06`, the American voice), quantized turbo with the
prompt wrote text nobody said, in a loop:

> Recuerda que el cliente de la misma frase es el que se puede hacer. Recuerda
> que el cliente de la misma frase es el que se puede hacer. …

for "Hazle rebase a la rama contra main y después corre make test y make
lint." The unquantized model with the same prompt, and the MLX runtime, wrote
that sentence correctly. An earlier run on much worse audio (macOS's built-in
voices, see the last section) showed the same family of failure in every
prompted variant: the prompt's own words, a stock subtitle credit, a loop.

It is rare, and it is the failure a user would notice most. A shipped prompt
needs a guard: reject output that repeats itself or echoes the prompt, and
transcribe again without the prompt.

### The guard, replayed on these results

`guard.py` holds the rule and replays it over the text already recorded; it
transcribes nothing new. It strips the prompt's echoed opener, and rejects
text that loops (a four-word run three times), is longer than 5.5 words per
second of audio, is mostly the prompt's own words, or is a stock subtitle
credit. For a rejected recording it takes the unprompted run of the same
engine on the same audio, which is what "transcribe again without the prompt"
would produce.

On the 105 ElevenLabs sentences:

| engine | opener stripped | rejected | correct text rejected | second pass accepted | WER % before | after |
|---|---|---|---|---|---|---|
| turbo-prompt (MLX) | 0 | 0 | 0 | – | 3.2 | 3.2 |
| cpp-turbo-prompt | 13 | 0 | 0 | – | 4.2 | 3.3 |
| cpp-turbo-q5-prompt | 11 | 1 | 0 | 1 | 9.1 | 4.0 |
| large-v3-prompt (MLX) | 0 | 0 | 0 | – | 4.2 | 4.2 |

- **whisper.cpp echoes the prompt's label in one recording in eight.** The
  prompt ends "Vocabulario: worktree, branch, …", and 13 of 105 transcripts
  through whisper.cpp began "Vocabulario: " before the right sentence. The
  MLX runtime never did it. Stripped, whisper.cpp's prompted turbo scores 3.3,
  level with MLX. A prompt written without a label might not be echoed at
  all; that was not tried.
- **The loop was caught and the second pass was right**: "Hazle rebase a la
  rama contra Main y después corre Make Test y Make Length."
- **Nothing correct was rejected**, here or on the 18 paragraphs (2 openers
  stripped, no rejection) or on the 70 macOS-voice recordings (2 rejections,
  a loop and "Subtitles by the Amara.org community", both really wrong, both
  second passes accepted).
- **It does not catch everything.** On bad audio one transcript was a
  fragment of the prompt's list followed by wrong words ("worktree, branch,
  move, and move"); the guard stripped the opener and let the rest through.
- Three rejections in 368 prompted transcripts is too few to call a rate.

## A language change between sentences

The 35 sentences each hold one switch or a few. A dictated paragraph changes
language between sentences too, and Whisper reads the language once per
30-second window. To test that, `make_paragraphs.py` joined the single-sentence
recordings into six paragraphs per voice (18 recordings, 20 to 47 s, half a
second of silence between sentences): Spanish and English sentences
alternating, a long run of one language and then the other, and mixed
sentences among pure ones.

| engine | WER % | paragraphs with a language lost (of 18) | the same audio, sentence by sentence, WER % |
|---|---|---|---|
| scribe | 0.3 | 0 | 0.6 |
| voxtral-4bit | 1.0 | 0 | 1.6 |
| cpp-turbo-prompt, cut at pauses of 0.35 s | 2.6 | 0 | – |
| cpp-turbo-prompt, cut at pauses of 0.2 s | 2.6 | 0 | – |
| cpp-turbo-prompt | 5.4 | 0 | 2.4 |
| turbo-prompt (MLX) | 8.8 | 2 | 0.7 |
| turbo (MLX) | 14.2 | 5 | – |
| cpp-turbo | 14.6 | 4 | 3.2 |

The lost column counts a paragraph when half or more of one language's words
are wrong, so it misses a single translated sentence in a long paragraph.

- **Whisper in one piece is worse on a paragraph than on its sentences.** The
  last column is the same audio transcribed one sentence at a time (the
  earlier run). Prompted turbo goes from 2.4 to 5.4 through whisper.cpp and
  from 0.7 to 8.8 on MLX. Voxtral and Scribe do not get worse.
- **What goes wrong is translation of a whole sentence.** After three Spanish
  sentences, "Don't touch the release workflow, I only want the fix for the
  settings dialog" came out of MLX turbo with the prompt as "No te toques el
  workflow de la liberación. Solo quiero la fixa para el diálogo de los
  ajustes." Through whisper.cpp with the prompt the same sentence survived
  there, and was translated once in the 47-second paragraph ("No te
  atracciones el workflow de la release…").
- **Cutting at pauses mostly fixes it.** `run.py --split-pauses 0.35` cuts the
  recording in the middle of every pause of that length and transcribes each
  piece separately, so the language is detected per piece. Error fell from 5.4
  to 2.6 and no sentence was translated. On the 105 single sentences, where a
  cut can only land inside a sentence, it cost nothing (4.4 against 4.2, a
  median of one piece per recording, three at most).
- **It is still not Voxtral.** What remains at 2.6: `ServeBean` for serve bin,
  stray spaces inside words that whisper.cpp wrote (`serv idor`), and the
  prompt's first word echoed at the start of a piece ("Vocabulario: necesito
  que…") twice in one paragraph. The guard has to strip that echo.
- **Time is not a problem.** A 47-second paragraph in one piece took 0.9 s
  through whisper.cpp. Cut at pauses, the pieces can be transcribed while the
  person is still talking; the last piece took 0.5 s at most.

Synthetic pauses are clean and exactly half a second. A person pauses less
evenly, and pauses in the middle of a sentence; the 0.2 s row is the nearest
thing measured to that.

## Technical terms

Terms kept, of 195: scribe 189, large-v3-prompt 185, cpp-turbo-prompt 182,
turbo-prompt 181, cpp-turbo-q5-prompt 177; Voxtral 167-170; unprompted Whisper
157-168.

- The prompt fixes names. Without it Whisper writes `Cloud` for Claude and
  runs words together (`BranchFix`, `MakeLint`); with it, `Claude`, `Codex`,
  `Kimi`, `worktree` and `make lint` come out right.
- Voxtral's misses are names it cannot be told: `Cloud` for Claude, `DIF`
  for diff, `Cervebin` for serve bin.
- No engine, Scribe included, got `serve bin` every time.
- Whisper writes file names as files unasked: `dispatch.rs`, `store.rs`.
- Casing is unstable (`Feature Flag`, `DIF`, `README`). The score ignores it.

## Speed and size

Model warm, audio already decoded. For Whisper the clock is the whole
transcription call, since it starts when the key is released. Voxtral was fed
80 ms of audio every 80 ms, as a microphone would; its clock starts when the
last sample is handed over.

| engine | end of audio to final text: median / p90 / max, s | first text after speech starts, s | load, s | memory, GB | download, GB |
|---|---|---|---|---|---|
| turbo (MLX) | 0.17 / 0.18 / 0.19 | – | 0.7-1.5 | 3.1 | 1.61 |
| large-v3 (MLX) | 0.33 / 0.36 / 0.45 | – | 1.2 | 5.0 | 3.08 |
| cpp-turbo | 0.40 / 0.42 / 0.43 | – | 0.5 | 1.9 | 1.62 |
| cpp-turbo-q5 | 0.42 / 0.44 / 0.51 | – | 0.2 | 0.9 | 0.57 |
| voxtral-4bit, 480 ms delay | 0.37 / 0.39 / 0.87 | 1.06 | 0.7 | 5.4 (see note) | 3.15 |
| voxtral-4bit, 2400 ms delay | 0.90 / 1.24 / 3.38 | 2.98 | 0.7 | 5.5 | 3.15 |
| voxtral-fp16 | 2.94 / 4.08 / 8.26 | 1.95 | 1.2 | 11.9 | 8.89 |
| scribe (cloud, includes upload) | 0.47 / 0.60 / 2.02 | – | – | – | – |

- The prompt adds nothing measurable (0.17 s and 0.18 s medians).
- **Load** is a fresh process with the weights already in the file cache. The
  first transcription after it takes 0.2-0.4 s for Whisper. A load from a
  truly cold disk was not measured (it needs the file cache purged, which
  needs root).
- **Memory** is macOS's physical footprint of the process for the Whisper
  rows. For Voxtral the footprint read 27-34 GB, because MLX keeps freed
  buffers in a cache the harness did not cap; the figure shown is MLX's own
  peak. A shipped engine would cap that cache, and what it then costs was not
  measured.
- **Voxtral fp16 does not keep up with speech on this Mac.** It decodes about
  14 tokens a second and the model needs 12.5 plus the encoder, so the text
  falls 0.6 to 2.6 s behind while you talk and the last words arrive about 3 s
  after you stop. The 4-bit weights decode about 67 tokens a second and stay
  level with the microphone.
- With the 4-bit weights, Voxtral's first words appear about 1.1 s after
  speech starts and its final text 0.37 s after it ends. Whisper's final text
  arrives 0.17-0.42 s after the end. So for push-to-talk, **Voxtral is not
  faster to the finished text**; what it adds is words appearing while you
  speak.

## Recommendation

**Ship Whisper large-v3-turbo through whisper.cpp, with a mixed-language
vocabulary prompt, a guard on the output, automatic language detection, and
the recording cut at pauses so each piece gets its own detection.**
It is the Rust-friendly route (no Python), model and runtime are MIT, its
finished text is ready 0.4 s after the key is released, and with the prompt it
made 4.2 errors per 100 words and translated one recording in 69.

**Quantized or not: the full file was chosen** (see the last sections). The q5_0 file is 0.57 GB and 0.9 GB of memory
against 1.62 GB and 1.9 GB, and scored 4.7 against 4.2 on the other 104
recordings. The one it lost is the invented loop above, which the unquantized model did not
produce. One event is not enough to say quantization caused it. With a working
guard, q5_0 is the better file to ship; without one, take the larger file.

**Not full large-v3.** Twice the size, memory and time, no accuracy gain.

**Voxtral Realtime: not as the first engine, and not ruled out as a second.**
Its accuracy is good without any prompt and it translates little. Against it:
3.15 GB and about 5 GB of memory beside Whisper's, no way to give it project
vocabulary, no gain in time to finished text, and the only port measured is
Python on MLX. Two things would settle it: whether live text while speaking
is wanted, and how a C or Rust port of the 4-bit weights performs. If live
text is wanted, a cheaper first experiment is Whisper turbo re-run on the
growing recording once a second (0.2-0.4 s a pass); that was not measured.

**The prompt is where a project's vocabulary goes.** Branch names, harness
names and the open place's file names could come from the place itself. The
prompt must itself mix the two languages; that is what tells Whisper not to
translate.

## What could not be measured, and why

- **Real speech and the person's own voice.** Not recorded. Synthetic voices
  are cleaner, evenly paced and free of room noise, so real error rates will
  be higher; whether the ranking holds is unknown. This is the largest gap.
- **How often the guard fires in real use.** It was replayed on recorded
  text, with three rejections in all; the retry it stands for was the
  unprompted run, not a second pass made at the time.
- **Cold-disk load time:** needs the file cache purged (root).
- **large-v3 through whisper.cpp**, and anything on a Mac smaller than an M5
  Max: not run. Voxtral's real-time margin in particular depends on the chip.
- **Voxtral outside MLX** (the C and Rust ports), and its memory with MLX's
  cache capped.
- **Dictation over a minute**, background noise, and a laptop microphone. The
  longest recording was 47 s.
- **Pause cutting on real speech.** The paragraphs have clean half-second
  gaps; a real detector (whisper.cpp ships Silero VAD) on a real voice was
  not run.
- **Whisper re-run on partial audio** as a route to live text.

## Decisions taken (David, 2026-11-27)

1. **Model: Whisper large-v3-turbo, the full file** (1.62 GB), not q5_0.
2. **No live text.** A moving wave shows that audio is being heard and
   recorded while the key is held; text appears when it is released. This
   removes the main case for Voxtral as a second engine.
3. **The model is downloaded, not bundled**, so the app stays small.
4. **The feature is off until the user turns it on.** Turning it on is what
   starts the download.
5. **A cloud engine is a later opt-in.**
6. **The person's own recordings come later.** The concern to settle with
   them is the one in "A language change between sentences".

### A switch from Whisper to ElevenLabs

Asked as a possibility, not decided. Nothing in the measurements stands in
its way. Both engines take a finished recording and return text, so the
choice can sit behind one setting with the same recording, wave and insertion
on either side. Scribe returned text 0.47 s after a single sentence and 0.9 s
after a paragraph, upload included, and was the most accurate engine in every
table here. What a switch adds to the work:

- the user's own ElevenLabs key, kept in the keychain and never in
  `ui-state.json`;
- a plain statement, where it is turned on, that recordings leave the Mac;
- what happens with no network or a refused key (fall back to Whisper, or
  say so and keep the recording);
- the cost per minute, which was not looked up.

Whether Scribe accepts a vocabulary list was not tested. It kept 189 of 195
terms without one.

### Added the same day

7. **The prompt** is a fixed mixed-language text shipped with the app plus a
   list of terms the user edits in Settings. Terms taken from the open place
   are left for later.
8. **Silence is detected and the recording cut there** before transcribing,
   after the key is released. Holding the key to talk and releasing it for
   the text does not change.
9. **A rejected transcript is transcribed again without the prompt, and the
   user is told** that it happened. If the second pass is rejected too,
   nothing is inserted and the user is told that.
10. **How often this happens is counted.** Counts only, never text or audio:
    transcriptions, openers stripped, rejections by reason, second passes
    accepted, and times nothing was inserted.

## Still open

1. **Silence detection**: a level threshold as in the harness, or
   whisper.cpp's Silero VAD. Not tried on a real voice.
2. **The prompt's wording**, since the label "Vocabulario:" is what
   whisper.cpp echoes.
3. **Where the counts go**: the app has no metrics store today that this note
   looked at.

## Appendix: the first run, on macOS's built-in voices

Before the ElevenLabs audio existed, every engine ran on the same sentences
spoken by Paulina (Mexican Spanish) and Samantha (US English), the voices
`say` ships. They cannot switch language: each reads the other language with
its own letter sounds. Error rates were 16-30% overall, and nearly all of it
was the voice. Those results are in `results/*/say-*.jsonl` and score with
`python score.py --sets say-paulina,say-samantha`. Two things from that run
are used above: the prompted variants' behaviour on unintelligible audio, and
the speed figures, which matched this run's.
