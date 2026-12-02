# Voice model bake-off: mixed Spanish-English dictation

A test harness, not a feature. It measures how local speech-to-text models
handle sentences that switch between Spanish and English, the way they would be
dictated to a coding agent. Nothing here is built into the app. The write-up
is `docs/proposals/voice-dictation-models.md`.

| File | What it is |
|---|---|
| `sentences.tsv` | the 35 test sentences, language-tagged, with the technical terms each must keep |
| `tts_elevenlabs.py` | speaks them with ElevenLabs voices into `audio/eleven-<voice>/` |
| `tts_say.py` | the same with macOS's built-in voices (a weak fallback, no account) |
| `make_paragraphs.py` | joins those recordings into paragraphs that change language between sentences (`audio/para-<voice>/`) |
| `run.py` | runs one engine over every audio set, records text and timings |
| `run.py --split-pauses 0.35` | the same, with each recording cut at pauses and transcribed piece by piece |
| `run_all.sh` | runs every engine in turn, then scores |
| `guard.py` | the output guard's rule, replayed over `results/` (strips the echoed prompt, rejects loops) |
| `score.py` | word error rate, switch-point losses, term survival, speed |
| `results/` | what each engine wrote (committed; the audio is not) |

## Add your own recordings

Real speech is the test that counts; synthetic voices are cleaner than you are.

1. Make a folder under `audio/`, for example `audio/david/`.
2. Record each sentence of `sentences.tsv` as you would say it to an agent, one
   file per sentence, named by its id: `mx01.m4a`, `me03.m4a`, … Any format
   ffmpeg reads works (Voice Memos' `.m4a`, QuickTime's audio recording, `.wav`).
   A second take is `mx01-take2.m4a`. You do not have to record all 35.
3. Anything else you want to test goes in the same folder with a transcript
   beside it: `standup.m4a` plus `standup.txt`. The transcript is what you
   said, in plain text. To get the switch-point numbers for it, mark the
   language as it changes: `[es]Haz el [en]merge [es]cuando pase`. Where two
   spellings are equally right, write `{dos|2}`.
4. Run the setup the write-up recommends and the three it is compared with,
   then read the result:

   ```sh
   cd scripts/spike/voice-bakeoff
   B=~/.cache/worktrees/worktrees/research-voice-model-bakeoff
   ONLY=cpp-turbo-prompt-split0.35,cpp-turbo-prompt,cpp-turbo,turbo-prompt ./run_all.sh david
   $B/venv/bin/python score.py --sets david --lost    # sentences where a language was lost
   $B/venv/bin/python guard.py --sets david --show    # what the output guard would strip or reject
   $B/venv/bin/python score.py --show mx05            # one sentence, every engine side by side
   ```

   `cpp-turbo-prompt-split0.35` is the recommended one: turbo through
   whisper.cpp, with the prompt, cut at pauses. A plain `./run_all.sh david`
   tries every engine and prints `FAILED` for any whose model is not on the
   disk (large-v3, Voxtral and the quantized turbo were removed after the
   first runs; "Set up from nothing" downloads them again). Scribe runs only
   when `ELEVENLABS_API_KEY` is exported, and it uploads the recordings:
   leave it unset to keep your voice on the Mac.
5. A run rewrites `results/<engine>/meta.json`, which holds the speed figures
   of the committed runs. To keep those, `git checkout -- 'results/*/meta.json'`
   before committing your `results/*/david.jsonl`.

Record in the room and with the microphone you would really use. Keep the
files out of git (`audio/` is ignored).

## Set up from nothing

Everything heavy lives outside the repository, in
`~/.cache/worktrees/worktrees/research-voice-model-bakeoff` (`BAKEOFF_HOME`).

```sh
B=~/.cache/worktrees/worktrees/research-voice-model-bakeoff; mkdir -p $B && cd $B
uv venv --python 3.12 venv
VIRTUAL_ENV=$B/venv uv pip install mlx-whisper mlx-audio cmake
# weights (Hugging Face cache): whisper turbo 1.6 GB, large-v3 3.1 GB, Voxtral 4-bit 3.1 GB, fp16 8.9 GB
$B/venv/bin/python -c "from huggingface_hub import snapshot_download as d; [d('mlx-community/'+m) for m in ['whisper-large-v3-turbo','whisper-large-v3-mlx','Voxtral-Mini-4B-Realtime-2602-4bit','Voxtral-Mini-4B-Realtime-2602-fp16']]"
# whisper.cpp, built here rather than installed
git clone --depth 1 --branch v1.9.6 https://github.com/ggml-org/whisper.cpp && cd whisper.cpp
PATH=$B/venv/bin:$PATH cmake -B build -DCMAKE_BUILD_TYPE=Release && PATH=$B/venv/bin:$PATH cmake --build build -j
sh models/download-ggml-model.sh large-v3-turbo && sh models/download-ggml-model.sh large-v3-turbo-q5_0
```

ffmpeg must be on PATH. Synthetic audio: `ELEVENLABS_API_KEY=… python
tts_elevenlabs.py --list`, then `--voice name=<id>` for each voice.

## How it scores

- **Normalization.** Lowercase, punctuation removed, apostrophes closed up
  (`don't` = `dont`). Accents are kept in the headline figure, so `esta` for
  `está` is an error; the "accents folded" column removes them. A short list of
  one-word/two-word spellings counts as equal (`work tree` = `worktree`; the
  whole list is `EQUIV` in `common.py`). Numbers are right as words or digits
  (`{dos|2}`), and a file name is right as spoken or as written
  (`dispatch punto rs` = `dispatch.rs`).
- **Word error rate** is edits (substitutions + deletions + insertions) over
  reference words, pooled over the sentences in a group, not averaged per
  sentence.
- **Minority language.** In a mixed sentence, the language with fewer words.
  "Minority words wrong" is the share of those words substituted or deleted.
  A sentence is counted "minority lost" when half or more of them are wrong,
  and "a language lost" when that is true of either language (Whisper
  sometimes translates the larger one). Whether a lost one was translated,
  dropped or mangled is read by a person from `score.py --lost`; the script
  only separates mostly-deleted from mostly-replaced.
- **Terms kept.** Each sentence lists the technical terms that must appear in
  the output, with accepted spellings.
- **Speed.** Audio is decoded to 16 kHz mono before any clock starts. For the
  Whisper engines "end of audio to final text" is the whole transcription
  call, because they start when you stop talking. Voxtral is fed 80 ms of
  audio every 80 ms, like a microphone; its clock starts when the last sample
  is handed over, and "first text" counts from the start of the audio. "Load"
  is a fresh process loading weights that are already in the file cache;
  "first transcription" is the slow first call after that.
- **Memory** is macOS's physical footprint of the engine's process
  (`footprint`), which counts GPU memory on Apple Silicon. For the MLX engines
  it also counts MLX's buffer cache; `meta.json` has MLX's own active and peak
  figures beside it.
