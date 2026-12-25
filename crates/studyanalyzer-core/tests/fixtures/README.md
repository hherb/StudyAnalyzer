# Test fixtures

- `article.xml`, `page.html`, `paper.md`, `paper.txt`, `paper.pdf`,
  `pdf_warnings_cut_short.pdf`: small synthetic papers written for this
  repository.
- `real_rct.xml`: a real paper, used by `tests/quote_threshold.rs` to measure
  the quote-acceptance threshold. JATS XML from Europe PMC.
  - Title: Erector spinae plane block added to intercostal nerve block versus
    intercostal nerve block alone for postoperative analgesia in
    video-assisted thoracoscopic surgery: A randomized controlled trial.
  - Journal: PLoS One, 2026. PMC ID: PMC13712513. PMID: 42945162.
  - Licence: Creative Commons Attribution 4.0 (CC BY 4.0),
    https://creativecommons.org/licenses/by/4.0/ . The text is unchanged; the
    authors retain copyright.
- `quotes.json`: hand-labelled quotes. Each case is
  `{ "paper": "article.xml" | "real_rct.xml", "quote", "accept", "expected"?, "why" }`;
  the top-level `papers` lists the papers used. `accept: true` only for the
  paper's own words, near-verbatim (case, whitespace, punctuation, dashes,
  accents, a dropped, doubled or added short word); a changed number,
  direction or negation, a replaced or moved word (the wrong arm, the arms
  swapped) or merged text is `false`. `expected` (when present; one case
  today, a clause from just past the paper's *No* quoted with its full stop,
  bmlib #950) is what the threshold or the guard is known to decide instead,
  and only ever `false` on an `accept: true` case (the test refuses any other
  use): a true accept that scores below a reject, or that the guard refuses
  (against a neighbouring sentence, or because it starts just past a negation
  and reads as a whole sentence). Its `why` says which.
- `handoff/`: hand-off files (`*.studyanalyzer`, JSON with the full text in
  base64, built from the papers above) and `cases.json`, which names each
  file's expected outcome. `tests/handoff_contract.rs` reads them; a sender's
  own tests can too. See `docs/handoff-format.md`.
- `rob2_algorithm.json`: bmlib's shared RoB 2 contract fixture, copied
  unchanged from bmlib at rev `3c3d8822f998b40ab0aebf16506983b5f10a0417`
  (`tests/fixtures/rob2_algorithm.json`), still the same at `8b7c326c`.
  `appraisal.rs`'s `derived_follows_bmlib` reads it. Compare it when bmlib is
  re-pinned, and copy it again if it changed.
