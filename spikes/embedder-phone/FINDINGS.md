# The search model on a phone (2026-12-31)

The measurement phase 4 of the design starts with: how fast the embedder is on
a real iPhone, how much memory it takes, and whether it needs Q8_0.

**Answer.** It works on an iPhone 13 Pro Max with the F16 file the app ships
on the desktop. A paper is indexed in about 7 s and a question embedded in
about 0.05 s. But bmlib first has to put fewer tokens in a batch: as it is, an
ordinary paper leaves 85 MB free and a paper with large tables fails
([bmlib #990](https://github.com/hherb/bmlib/issues/990)).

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
- The runs are in `results.jsonl`, with the phone's thermal state (0 nominal to
  3 critical). Missing: the very first F16 run at 512, whose log a later one
  overwrote, and a few lines llama.cpp's own log ran into. A run at 512 ends in
  *failed*: the harness refuses the table-like chunk, which is longer.

## Memory

| Tokens in a batch | Peak, F16 | The paper | 16 table-like chunks |
|---|---|---|---|
| bmlib's own (up to 8,192) | 3,221 MB, 85 MB left after it | indexed, both runs | **fails** |
| 2,048 | 3,221 MB | indexed once, **failed once** | embedded, the once it got there |
| 1,024 | 2,240 MB | indexed, all 3 runs | embedded |
| 512 | 697 MB | indexed, every run | not run: a chunk is 558 tokens |

In the number iOS limits, Q8_0 needs the same: 3,221 MB with bmlib's own
batches; at 512, 693 MB in two runs and 1,163 MB in a third. But the weights are
not in that number. With them (resident memory, after the paper at 512), F16
holds 1.76 to 1.86 GB of the phone's memory and **Q8_0 1.27 to 1.33 GB, about
0.5 GB less**. The weights are mapped from the file, so iOS should be able to
drop them when memory is short and read them again, at a cost in time. That was
not tested.

**Why.** llama.cpp reserves room for the logits of every token in a batch, 1 MB
each with this model's 250,002-word vocabulary, though an embedding never reads
them. The buffer of one batch is not always freed before the next is asked for,
so the peak can be two of them: that is why 2,048 failed once and passed once.
Beside its weights the model needs little. The same happens on a Mac, which has
the room: 3.3 GB for this paper, and 8.6 GB for the 16 table-like chunks.

## Speed

The whole paper, with the phone at thermal state 0 or 1 when the run began:

| Tokens in a batch | F16 | Q8_0 |
|---|---|---|
| 1,024 | 7.6 s, 7.6 s | not run |
| 512 | 6.7 s, 6.6 s, 6.7 s, 6.7 s | 7.3 s, 6.9 s |

A question takes 0.05 s.


- A hot phone (thermal state 2) is slower and uneven: 7.4 to 17 s for the same
  paper. It was in that state straight after the models were copied to it, and
  again after about five runs in a row.
- Loading the model takes 0.4 to 1.5 s.
- For comparison, the development Mac (M3 Max) does 25 to 39 chunks/s.

## Accuracy

Cosine with the Mac's F16 vectors, over the 55 chunks:

| On the phone | Lowest | Median |
|---|---|---|
| F16, bmlib's own batches | 1.000000 | 1.000000 |
| F16, 512 tokens | 0.999999 | 1.000000 |
| Q8_0, 512 tokens | 0.999506 | 0.999620 |

## Switching to another app

With *Settings* opened in the middle of a run, iOS suspended the app, and the
run went on when the app came back: all 5 passes finished with no error. Tried
once. Not tried: a stay long enough for iOS to end the app, which would lose
the paper's index so far (`index_paper` stores nothing until it is done).

## What follows for the plan

1. **Fix bmlib #990 first**, with 512 tokens in a batch: the least memory, and
   no slower. The desktop gains too.
2. **F16 is enough on this phone.** Q8_0 is no faster and gets no more out of
   iOS's limit, but it is the smaller file (0.63 GB against 1.16 GB) and holds
   about 0.5 GB less of the phone's memory. That could matter on a phone with
   less of it, so measure one before settling. The choice is the maintainer's.
3. **Loading the model only when it is needed** is what the app does already:
   only a paper that does not fit the chat model's window needs it.
4. **The app's own iOS build** has one compile error left, the keychain store's
   missing feature
   ([#74](https://github.com/hherb/StudyAnalyzer/issues/74)). With it turned
   on, the whole app type-checks for iOS.

## Not measured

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
