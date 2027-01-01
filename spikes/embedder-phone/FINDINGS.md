# The search model on a phone (2026-12-31)

The measurement phase 4 of the design starts with: how fast the embedder is on
a real iPhone, how much memory it takes, and whether it needs Q8_0.

**Answer.** It works on an iPhone 13 Pro Max with the F16 file the app ships
on the desktop, given fewer tokens in a batch than bmlib used when this was
measured. With 512, a paper is indexed in about 7 s and a question embedded in
about 0.05 s. With bmlib's batches as they were (up to 8,192 tokens), an
ordinary paper reached the limit iOS sets and a batch of table-like chunks
failed ([bmlib #990](https://github.com/hherb/bmlib/issues/990), since fixed in
[bmlib PR #994](https://github.com/hherb/bmlib/pull/994)).

## How it was measured

- **Phone**: iPhone 13 Pro Max (A15, 6 GB), iOS 27.3.1, on a cable. iOS allows
  the app about 3,220 MB.
- **Paper**: `real_rct.xml`, a real trial of 36,502 characters: 55 chunks, sent
  16 at a time as `index_paper` does.
- **Code**: bmlib `ccac2838`, `llama-cpp-2` 0.1.159, on Metal. "bmlib's own" is
  its `Embedder`, as the app calls it. The other batch sizes run the same model
  in a smaller llama.cpp context.
- **Memory** is the peak the system charges to the process (`phys_footprint`),
  which is what iOS limits. The model file is mapped, so its weights are mostly
  not in that number.
- **Table-like chunks**: one batch of 16 chunks, each a table cell repeated to
  the longest a chunk may be. No real paper with large tables was run.
- The runs are in `results.jsonl`, with the phone's thermal state (0 nominal to
  3 critical). Missing: the very first F16 run at 512, whose log a later one
  overwrote, and six *load* lines llama.cpp's own log ran into. A run at 512
  ends in *failed*: the harness refuses the table-like chunk, which is longer.
  The first three runs in the file are from before the harness had that step,
  so their *unloaded* does not mean the table-like chunks passed.
- The `mac-` runs there are the development Mac's (M3 Max), made on 2027-01-01
  with the harness as it is now; their thermal state (-1) was not asked for.
  Since the phone runs it names the model in its first line and really keeps the
  phone awake; what it measures is the same.

## Memory

| Tokens in a batch | Peak, F16 | The paper | 16 table-like chunks |
|---|---|---|---|
| bmlib's own (up to 8,192) | 3,221 MB (the limit), 85 MB left after the paper | indexed, both runs | **fails** |
| 2,048 | 3,221 MB (the limit) | indexed once, **failed once** | embedded, the once it got there |
| 1,024 | 2,240 MB | indexed, all 3 runs | embedded |
| 512 | 697 MB | indexed, every run | not run: a chunk is 558 tokens |

A peak of 3,221 MB is all iOS allows, so it is the least those runs wanted, not
what they need. After the paper the process still held 3,136 MB with bmlib's own
batches and 2,242 MB with 2,048.

In the number iOS limits, Q8_0 needs the same: with bmlib's own batches it
reaches the limit too, and holds 3,135 MB after the paper; at 512 it peaks at
692 and 693 MB in two runs and 1,163 MB in a third. But the weights are not in
that number. With them (resident memory, after the paper at 512), F16 holds 1.76
to 1.86 GB of the phone's memory and **Q8_0 1.27 to 1.33 GB, about 0.5 GB
less**. With bmlib's own batches the difference does not show (F16 1.85 and
2.02 GB, Q8_0 1.97 GB). The weights are mapped from the file, so iOS should be
able to drop them when memory is short and read them again, at a cost in time.
That was not tested.

**Why.** llama.cpp reserves room for the logits of every token in a batch, 1 MB
each with this model's 250,002-word vocabulary, though an embedding never reads
them. It seems that the buffer of one batch is not always freed before the next
is asked for, so the peak can be two of them: that would be why 2,048 failed
once and passed once. Beside its weights the model needs little. The same
happens on a Mac, which has the room: 3.3 GB for this paper, and 8.6 GB for the
16 table-like chunks.

## Speed

The whole paper, with the phone at thermal state 0 or 1 when the run began:

| Tokens in a batch | F16 | Q8_0 |
|---|---|---|
| 1,024 | 7.6 s, 7.6 s | not run |
| 512 | 6.7 s, 6.6 s, 6.7 s, 6.7 s | 7.3 s, 6.9 s |

A question takes 0.05 s.

- **bmlib's own batches were timed only on a hot phone** (thermal state 2):
  13.8 s and 9.0 s with F16, 17.1 s with Q8_0.
- A hot phone is slower and uneven: at 512, F16 took 7.7 to 13.8 s and Q8_0
  16.3 s. It was in that state straight after the models were copied to it, and
  again after four runs in a row.
- Loading the model takes 0.4 to 1.5 s.
- For comparison, the development Mac does 33 to 35 chunks/s with F16 and
  bmlib's own batches, and 47 to 52 with 512 tokens in a batch. The phone does
  about 8 with 512.

## Accuracy

Cosine with the Mac's F16 vectors, over the 55 chunks:

| On the phone | Lowest | Median |
|---|---|---|
| F16, bmlib's own batches | 1.000000 | 1.000000 |
| F16, 512 tokens | 0.999999 | 1.000000 |
| Q8_0, 512 tokens | 0.999506 | 0.999620 |

The vectors are not kept here. The Mac's own, compared the same way, give the
same picture: at 512 the lowest is 0.999999 for F16 and 0.999507 for Q8_0.

## Switching to another app

With *Settings* opened in the middle of a run, iOS suspended the app, and the
run went on when the app came back: all 5 passes finished with no error. The
pass it was suspended in reads 63.9 s in `results.jsonl`. Tried once. Not tried:
a stay long enough for iOS to end the app, which would lose the paper's index so
far (`index_paper` stores nothing until it is done).

## What follows for the plan

1. **Fix bmlib #990 first** (bmlib PR #994, merged), with 512 tokens in a batch:
   the least memory, no slower than 1,024 on the phone, and faster than bmlib's
   own batches on the Mac. The desktop gains too.
2. **Phones use Q8_0** (the maintainer's decision, 2026-12-31). F16 is enough
   on this phone, and Q8_0 is no faster and gets no more out of iOS's limit.
   But it is the smaller file (0.63 GB against 1.16 GB) and holds about 0.5 GB
   less of the phone's memory, which could matter on a phone with less of it.
3. **Loading the model only when it is needed** is what the app does already:
   only a conversation that does not fit the chat model's window needs it, or
   one with a model whose window is not known. Once loaded, it stays in memory
   until the app quits, which phase 4's design should look at.
4. **The app's own iOS build** had one compile error left, the keychain store's
   missing feature
   ([#74](https://github.com/hherb/StudyAnalyzer/issues/74); bmlib PR #998,
   merged). With it turned on, the whole app type-checks for iOS, but no key
   could be saved: the `keyring` crate's `v1` interface opens no store there,
   which that PR also fixes.

## Not measured

- **The fixed embedder of bmlib PR #994.** The 512 runs here used a smaller
  llama.cpp context, not bmlib's own code.
- **bmlib's own batches on a cool phone.**
- **A phone or iPad with less memory**, where iOS allows less.
- **Android.**
- **Inside the app**, with the web view and MuPDF running beside the model.
- **The hand-off's 370 MB peak**
  ([#70](https://github.com/hherb/StudyAnalyzer/issues/70)). It would fit in
  what the phone allows, also beside a fixed embedder; the peak itself was not
  measured here.
- **The battery**, and many papers in a row.

## Running it again

`phone.sh` says what it needs. In short, with `DEVICE`, `TEAM` and `PROFILE`
set:

```sh
./phone.sh install
./phone.sh model ~/.cache/bmlib/models/snowflake-arctic-embed-l-v2.0-F16.gguf
./phone.sh run snowflake-arctic-embed-l-v2.0-F16.gguf 512 3   # 0: bmlib's own
./phone.sh remove
```

The same run on a Mac: `cargo run --release --bin host -- <model> <vectors.bin>
512 3`.
