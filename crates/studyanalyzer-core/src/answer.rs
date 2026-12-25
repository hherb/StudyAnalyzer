//! Quote marks in a model's answer: split them out, find each in the paper.
//!
//! The model wraps every quote in `<q>…</q>`; an answer without a single
//! `<q>` has its `“…”` taken as quotes instead. Each closed quote is located
//! with bmlib's `find_passage`; what is stored and highlighted is the paper's
//! own span, never the model's copy.

use crate::config::{
    FALLBACK_QUOTE_CLOSE, FALLBACK_QUOTE_MIN_WORDS, FALLBACK_QUOTE_OPEN, QUOTE_CLOSE, QUOTE_OPEN,
};
use crate::conversations::NewQuote;
use bmlib::citations::passage_match::{find_passage, InvalidSimilarity};
use bmlib::fulltext::canonical::{CanonicalText, TextSpan};
use serde::Serialize;

/// Characters a model wraps around a quote that are not part of the paper's text.
const QUOTE_MARKS: &str = "\"'“”‘’«»…「」『』";

/// One part of a raw answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Plain text between quotes.
    Text(String),
    /// A quote; `closed` is false when the answer ended before `</q>`.
    Quote {
        /// The text between the marks.
        text: String,
        /// Whether the closing mark was seen.
        closed: bool,
        /// True for `<q>`, false for a curly-quote fallback, whose words stay
        /// in the answer when the paper does not have them.
        tagged: bool,
    },
}

/// One part of an answer as shown to the user.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnswerPiece {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// A citation marker for a located quote.
    Cite {
        /// The citation number.
        number: u32,
    },
}

/// The result of locating an answer's quotes in the paper.
#[derive(Debug, Clone, PartialEq)]
pub struct Located {
    /// The answer to show: text and numbered citations.
    pub pieces: Vec<AnswerPiece>,
    /// Every quote of the answer, in order, located or not.
    pub quotes: Vec<NewQuote>,
}

/// Appends `text` to `out`, merging with a text piece already last.
fn push_text(out: &mut Vec<AnswerPiece>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(AnswerPiece::Text { text: last }) = out.last_mut() {
        last.push_str(text);
    } else {
        out.push(AnswerPiece::Text { text: text.into() });
    }
}

/// Splits a raw answer on `<q>` / `</q>` (case-sensitive, no nesting), or,
/// when it has no `<q>` at all, on `“` / `”`.
///
/// A close mark outside a quote is text; a `<q>` left open at the end is
/// `closed: false`. Curly marks are also ordinary punctuation, so an unmatched
/// `“` and a pair around fewer than [`FALLBACK_QUOTE_MIN_WORDS`] words stay
/// text.
pub fn parse_answer(content: &str) -> Vec<Piece> {
    let tagged = content.contains(QUOTE_OPEN);
    let (open, close) = if tagged {
        (QUOTE_OPEN, QUOTE_CLOSE)
    } else {
        (FALLBACK_QUOTE_OPEN, FALLBACK_QUOTE_CLOSE)
    };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut rest = content;
    let push = |pieces: &mut Vec<Piece>, t: &str| {
        if t.is_empty() {
            return;
        }
        if let Some(Piece::Text(last)) = pieces.last_mut() {
            last.push_str(t);
        } else {
            pieces.push(Piece::Text(t.into()));
        }
    };
    while let Some(i) = rest.find(open) {
        let after = &rest[i + open.len()..];
        match after.find(close) {
            Some(j)
                if tagged || after[..j].split_whitespace().count() >= FALLBACK_QUOTE_MIN_WORDS =>
            {
                push(&mut pieces, &rest[..i]);
                pieces.push(Piece::Quote {
                    text: after[..j].into(),
                    closed: true,
                    tagged,
                });
                rest = &after[j + close.len()..];
            }
            Some(j) => {
                // A short curly-quoted term: keep it, marks and all, as text.
                let end = i + open.len() + j + close.len();
                push(&mut pieces, &rest[..end]);
                rest = &rest[end..];
            }
            None if tagged => {
                push(&mut pieces, &rest[..i]);
                pieces.push(Piece::Quote {
                    text: after.into(),
                    closed: false,
                    tagged,
                });
                rest = "";
            }
            None => break,
        }
    }
    push(&mut pieces, rest);
    pieces
}

/// Trims whitespace, then quotation marks and `…` / `...` at either end.
pub fn clean_quote(quote: &str) -> &str {
    let mut s = quote.trim();
    loop {
        let t = s
            .trim_matches(|c| QUOTE_MARKS.contains(c))
            .trim()
            .trim_start_matches("...")
            .trim_end_matches("...")
            .trim();
        if t == s {
            return s;
        }
        s = t;
    }
}

/// Finds each closed quote in the paper and numbers the ones found.
///
/// An unclosed quote, an empty one, or one `find_passage` rejects keeps its
/// place in `quotes` with `number: None` (and, when bmlib's guard refused a
/// match, its reason in `contradiction`) and gets no piece in `pieces`.
///
/// # Errors
/// Passes on `find_passage`'s [`InvalidSimilarity`] for a bad `min_similarity`.
pub fn locate(
    pieces: &[Piece],
    canonical: &CanonicalText,
    min_similarity: f64,
) -> Result<Located, InvalidSimilarity> {
    let mut out = Vec::new();
    let mut quotes = Vec::new();
    let mut next = 1u32;
    for piece in pieces {
        match piece {
            Piece::Text(t) => push_text(&mut out, t),
            Piece::Quote {
                text,
                closed,
                tagged,
            } => {
                let cleaned = clean_quote(text);
                let m = if *closed && !cleaned.is_empty() {
                    Some(find_passage(cleaned, &canonical.text, min_similarity)?)
                } else {
                    None
                };
                // A rejected match still reports how close it came, and why the
                // guard refused it if it did.
                let similarity = m.as_ref().map_or(0.0, |m| m.similarity);
                let contradiction = m
                    .as_ref()
                    .and_then(|m| m.contradiction)
                    .map(|k| k.as_str().to_string());
                match m.and_then(|m| m.span) {
                    Some(s) => {
                        out.push(AnswerPiece::Cite { number: next });
                        quotes.push(NewQuote {
                            number: Some(next),
                            quote: text.clone(),
                            span: Some(TextSpan {
                                start: s.start,
                                end: s.end,
                            }),
                            similarity,
                            contradiction: None,
                        });
                        next += 1;
                    }
                    None => {
                        if !tagged {
                            push_text(
                                &mut out,
                                &format!("{FALLBACK_QUOTE_OPEN}{text}{FALLBACK_QUOTE_CLOSE}"),
                            );
                        }
                        quotes.push(NewQuote {
                            number: None,
                            quote: text.clone(),
                            span: None,
                            similarity,
                            contradiction,
                        })
                    }
                }
            }
        }
    }
    Ok(Located {
        pieces: out,
        quotes,
    })
}

/// Rebuilds the pieces of a stored turn from its raw answer and stored quotes.
///
/// Quote pieces map to `quotes` by position. A quote with no stored quote at
/// its position (a stopped or failed turn stores none), or an unfound fallback
/// quote, becomes text in curly quotes, so nothing the model wrote is lost.
pub fn answer_pieces(answer: &str, quotes: &[NewQuote]) -> Vec<AnswerPiece> {
    let mut out = Vec::new();
    let mut k = 0;
    for piece in parse_answer(answer) {
        match piece {
            Piece::Text(t) => push_text(&mut out, &t),
            Piece::Quote { text, tagged, .. } => {
                match quotes.get(k) {
                    Some(NewQuote {
                        number: Some(number),
                        ..
                    }) => out.push(AnswerPiece::Cite { number: *number }),
                    Some(_) if tagged => {}
                    _ => push_text(
                        &mut out,
                        &format!("{FALLBACK_QUOTE_OPEN}{text}{FALLBACK_QUOTE_CLOSE}"),
                    ),
                }
                k += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MIN_QUOTE_SIMILARITY;
    use bmlib::fulltext::canonical::{canonical_from_html, canonical_from_markdown};

    /// A small paper with the two sentences the tests quote.
    fn paper() -> CanonicalText {
        canonical_from_markdown(
            "# Trial\n\n## Results\n\nOf 412 patients, 61 were over 75 years.\n\nThe hazard ratio was 0.95.\n",
        )
    }

    /// A closed `<q>` quote piece.
    fn q(t: &str) -> Piece {
        Piece::Quote {
            text: t.into(),
            closed: true,
            tagged: true,
        }
    }

    /// A closed curly-quote fallback piece.
    fn cq(t: &str) -> Piece {
        Piece::Quote {
            text: t.into(),
            closed: true,
            tagged: false,
        }
    }

    /// Quote marks split the answer; text around them is kept.
    #[test]
    fn parses_quotes() {
        assert_eq!(
            parse_answer("A <q>x</q> b <q>y</q>."),
            vec![
                Piece::Text("A ".into()),
                q("x"),
                Piece::Text(" b ".into()),
                q("y"),
                Piece::Text(".".into())
            ]
        );
    }

    /// An answer with no `<q>` falls back to curly quotes (a model that ignored
    /// the format), and its quote is located.
    #[test]
    fn curly_quotes_without_tags() {
        let raw = "Over 75: “Of 412 patients, 61 were over 75 years.”";
        let p = parse_answer(raw);
        assert_eq!(
            p,
            vec![
                Piece::Text("Over 75: ".into()),
                cq("Of 412 patients, 61 were over 75 years.")
            ]
        );
        let l = locate(&p, &paper(), MIN_QUOTE_SIMILARITY).unwrap();
        assert_eq!(l.quotes[0].number, Some(1));
        assert_eq!(answer_pieces(raw, &l.quotes), l.pieces);
    }

    /// One `<q>` anywhere turns the fallback off: curly quotes stay text.
    #[test]
    fn a_tag_turns_the_fallback_off() {
        assert_eq!(
            parse_answer("“a b c” <q>d</q>"),
            vec![Piece::Text("“a b c” ".into()), q("d")]
        );
    }

    /// A fallback quote not found in the paper keeps its words in the answer
    /// (curly quotes are also prose), and is still listed as not found.
    #[test]
    fn unfound_curly_quote_stays_in_the_text() {
        let raw = "See “a made up sentence” and “The hazard ratio was 0.95.”";
        let l = locate(&parse_answer(raw), &paper(), MIN_QUOTE_SIMILARITY).unwrap();
        assert_eq!(
            l.pieces,
            vec![
                AnswerPiece::Text {
                    text: "See “a made up sentence” and ".into()
                },
                AnswerPiece::Cite { number: 1 }
            ]
        );
        let numbers: Vec<_> = l.quotes.iter().map(|q| q.number).collect();
        assert_eq!(numbers, vec![None, Some(1)]);
        assert_eq!(answer_pieces(raw, &l.quotes), l.pieces);
    }

    /// A curly-quoted term shorter than the minimum is a term, not a quote.
    #[test]
    fn short_curly_quote_is_text() {
        assert_eq!(
            parse_answer("The “per-protocol” set."),
            vec![Piece::Text("The “per-protocol” set.".into())]
        );
    }

    /// An unmatched `“` (or German `„…“`) is text, never a quote that swallows
    /// the rest of the answer; so is a stray `”`.
    #[test]
    fn unmatched_curly_marks_are_text() {
        for raw in [
            "The drug is “safe, they say",
            "„kein Unterschied“ bei",
            "a ” b",
        ] {
            assert_eq!(parse_answer(raw), vec![Piece::Text(raw.into())], "{raw}");
        }
    }

    /// A closing mark with nothing open is ordinary text.
    #[test]
    fn stray_close_is_text() {
        assert_eq!(
            parse_answer("a </q> b"),
            vec![Piece::Text("a </q> b".into())]
        );
    }

    /// An answer cut off inside a quote marks it unclosed.
    #[test]
    fn unclosed_quote_is_marked() {
        let p = parse_answer("A <q>par");
        assert_eq!(
            p.last(),
            Some(&Piece::Quote {
                text: "par".into(),
                closed: false,
                tagged: true
            })
        );
    }

    /// A `<q>` inside a quote belongs to the quote.
    #[test]
    fn no_nesting() {
        assert_eq!(parse_answer("<q>a <q>b</q>"), vec![q("a <q>b")]);
    }

    /// Marks and ellipses around a quote are removed, inner dots kept.
    #[test]
    fn clean_strips_marks() {
        assert_eq!(
            clean_quote(" “…61 were over 75 years.” "),
            "61 were over 75 years."
        );
        assert_eq!(clean_quote("\"...x...\""), "x");
        assert_eq!(clean_quote(" “…” "), "");
    }

    /// The stored span is the paper's wording, not the model's copy.
    #[test]
    fn located_text_is_the_papers() {
        let c = paper();
        let l = locate(&[q("of 412 patients, 61 were over 75 years")], &c, 0.95).unwrap();
        let span = l.quotes[0].span.unwrap();
        let shown = c.span_text(span).unwrap();
        assert!(shown.starts_with("Of 412 patients"), "{shown}");
        assert_ne!(shown, l.quotes[0].quote);
        assert_eq!(l.pieces, vec![AnswerPiece::Cite { number: 1 }]);
    }

    /// A quote that changes a number never cites: it is unlocated at the
    /// app's threshold and, through bmlib's guard (#632), at a loose one too.
    /// Only a match that reached the threshold is checked, so only the loose
    /// one says why.
    #[test]
    fn changed_number_is_refused_and_says_why() {
        let c = paper();
        let quote = [q("The hazard ratio was 0.59.")];
        for (threshold, why) in [(MIN_QUOTE_SIMILARITY, None), (0.8, Some("number"))] {
            let l = locate(&quote, &c, threshold).unwrap();
            assert_eq!(l.quotes[0].number, None, "at {threshold}");
            assert_eq!(l.quotes[0].span, None, "at {threshold}");
            assert_eq!(l.quotes[0].contradiction.as_deref(), why, "at {threshold}");
            assert!(l.pieces.is_empty());
        }
    }

    /// At the app's threshold a Chinese quote with a character dropped is
    /// cited, one with its first character replaced is refused with the reason
    /// (bmlib #946), and `「…」` around a verbatim one is no part of it.
    #[test]
    fn chinese_quote_is_located_or_refused_with_the_reason() {
        let sentence = "主要终点是术后二十四小时内的疼痛评分并且由不知情的评估者在病房内逐一记录";
        let c = canonical_from_markdown(&format!(
            "# 试验\n\n## 方法\n\n患者被随机分为两组，{sentence}，所有分析均按意向治疗进行。\n"
        ));
        for (quote, number, why) in [
            (format!("「{sentence}」"), Some(1), None),
            (sentence.replace("并且", "并"), Some(1), None),
            (sentence.replace("主要", "次要"), None, Some("word")),
        ] {
            let l = locate(&[q(&quote)], &c, MIN_QUOTE_SIMILARITY).unwrap();
            assert_eq!(l.quotes[0].number, number, "{quote}");
            assert_eq!(l.quotes[0].contradiction.as_deref(), why, "{quote}");
        }
    }

    /// The paper's own words from just past its "not" are refused with the
    /// reason when they read as a whole sentence, even verbatim (bmlib #950) or
    /// with a full stop the paper does not have there; without one they are cited.
    #[test]
    fn verbatim_quote_past_a_negation_is_refused_with_the_reason() {
        let clause = "differ significantly between the two treatment groups";
        let c = canonical_from_markdown(&format!(
            "# Trial\n\n## Results\n\nPain scores did not {clause} at any time point.\n"
        ));
        for (quote, number, verbatim, why) in [
            (format!("{clause} at any time point"), Some(1), true, None),
            (
                format!("{clause} at any time point."),
                None,
                true,
                Some("negation"),
            ),
            (format!("{clause}."), None, false, Some("negation")),
        ] {
            let l = locate(&[q(&quote)], &c, MIN_QUOTE_SIMILARITY).unwrap();
            assert_eq!(l.quotes[0].number, number, "{quote}");
            assert_eq!(l.quotes[0].span.is_some(), number.is_some(), "{quote}");
            assert_eq!(l.quotes[0].similarity == 1.0, verbatim, "{quote}");
            assert_eq!(l.quotes[0].contradiction.as_deref(), why, "{quote}");
        }
    }

    /// A quote that runs the paper's exponent into its number is refused with
    /// the reason (bmlib #528); one that keeps it is cited, and so is one that
    /// has it where the paper's text lost it (a PDF's raised digit, a MathML
    /// power, a text stored before `jats-8` that something points into).
    #[test]
    fn quote_that_loses_an_exponent_is_refused_with_the_reason() {
        for (printed, quoted, number, why) in [
            ("10³", "103", None, Some("number")),
            ("10³", "10³", Some(1), None),
            ("103", "10³", Some(1), None),
        ] {
            let c = canonical_from_markdown(&format!(
                "# Trial\n\n## Results\n\nThe viral load fell to {printed} copies per millilitre.\n"
            ));
            let quote = q(&format!("fell to {quoted} copies per millilitre"));
            let l = locate(&[quote], &c, MIN_QUOTE_SIMILARITY).unwrap();
            assert_eq!(l.quotes[0].number, number, "{quoted} for {printed}");
            assert_eq!(l.quotes[0].similarity, 1.0, "{quoted} for {printed}");
            assert_eq!(
                l.quotes[0].contradiction.as_deref(),
                why,
                "{quoted} for {printed}"
            );
        }
    }

    /// A `<sup>` of digits reaches the paper's text as the exponent it is
    /// (bmlib #952), so on a text read from HTML a quote that flattens it is
    /// refused and one that keeps it is cited.
    #[test]
    fn markup_exponent_is_kept_in_the_text_and_guarded() {
        let c = canonical_from_html(
            "<h1>Trial</h1><h2>Results</h2>\
             <p>The viral load fell to 10<sup>3</sup> copies per millilitre.</p>",
        )
        .unwrap();
        assert!(c.text.contains("fell to 10³ copies"), "{}", c.text);
        for (quoted, number, why) in [("103", None, Some("number")), ("10³", Some(1), None)] {
            let quote = q(&format!("fell to {quoted} copies per millilitre"));
            let l = locate(&[quote], &c, MIN_QUOTE_SIMILARITY).unwrap();
            assert_eq!(l.quotes[0].number, number, "{quoted}");
            assert_eq!(l.quotes[0].contradiction.as_deref(), why, "{quoted}");
        }
    }

    /// A located quote and a quote nothing came close to carry no contradiction.
    #[test]
    fn no_contradiction_without_a_refused_match() {
        let c = paper();
        let l = locate(
            &parse_answer(
                "<q>of 412 patients, 61 were over 75 years</q> <q>a quarter were elderly</q>",
            ),
            &c,
            MIN_QUOTE_SIMILARITY,
        )
        .unwrap();
        assert_eq!(l.quotes[0].number, Some(1));
        assert_eq!(l.quotes[0].contradiction, None);
        assert_eq!(l.quotes[1].number, None);
        assert_eq!(l.quotes[1].contradiction, None);
    }

    /// A paraphrase is not located: no citation, but the quote is kept.
    #[test]
    fn paraphrase_unlocated() {
        let l = locate(
            &parse_answer("<q>a quarter of the patients were elderly</q>"),
            &paper(),
            0.95,
        )
        .unwrap();
        assert_eq!(l.quotes[0].number, None);
        assert_eq!(l.quotes[0].span, None);
        assert!(l.pieces.is_empty());
    }

    /// A near miss is rejected but keeps the similarity `find_passage` reported.
    #[test]
    fn rejected_quote_keeps_its_similarity() {
        let c = paper();
        let l = locate(
            &[q("Of 412 patients, 61 were over 80 years of age")],
            &c,
            0.95,
        )
        .unwrap();
        let sim = l.quotes[0].similarity;
        assert_eq!(l.quotes[0].number, None);
        assert!(sim > 0.0 && sim < MIN_QUOTE_SIMILARITY, "{sim}");
    }

    /// Numbers count located quotes only; unlocated ones keep their place.
    #[test]
    fn numbers_in_order() {
        let p = parse_answer(
            "<q>Of 412 patients, 61 were over 75 years.</q> and <q>nonsense that is absent</q> and <q>The hazard ratio was 0.95.</q>",
        );
        let l = locate(&p, &paper(), 0.95).unwrap();
        let n: Vec<_> = l.quotes.iter().map(|q| q.number).collect();
        assert_eq!(n, vec![Some(1), None, Some(2)]);
    }

    /// A bad similarity is reported, not unwrapped.
    #[test]
    fn bad_similarity_is_an_error() {
        assert!(locate(&[q("x")], &paper(), 2.0).is_err());
    }

    /// An unclosed or empty quote is never located.
    #[test]
    fn unclosed_and_empty_unlocated() {
        let p = parse_answer("<q>Of 412 patients, 61 were over 75 years.");
        assert_eq!(locate(&p, &paper(), 0.95).unwrap().quotes[0].number, None);
        let l = locate(&[q(" “…” ")], &paper(), 0.95).unwrap();
        assert_eq!(l.quotes[0].number, None);
    }

    /// A stored turn rebuilds to the pieces shown live.
    #[test]
    fn pieces_rebuild() {
        let raw = "See <q>Of 412 patients, 61 were over 75 years.</q> but <q>made up words</q> and <q>The hazard ratio was 0.95.</q> ok";
        let l = locate(&parse_answer(raw), &paper(), 0.95).unwrap();
        assert_eq!(answer_pieces(raw, &l.quotes), l.pieces);
    }

    /// Quotes with nothing stored come back as curly-quoted text, merged.
    #[test]
    fn pieces_without_stored_quotes() {
        assert_eq!(
            answer_pieces("A <q>x</q> b <q>y", &[]),
            vec![AnswerPiece::Text {
                text: "A “x” b “y”".into()
            }]
        );
    }

    /// Empty input has no pieces.
    #[test]
    fn empty_input_has_no_pieces() {
        assert!(parse_answer("").is_empty());
    }

    /// An empty quote is a quote piece and is never located.
    #[test]
    fn empty_quote_is_unlocated() {
        let p = parse_answer("<q></q>");
        assert_eq!(p, vec![q("")]);
        let l = locate(&p, &paper(), 0.95).unwrap();
        assert_eq!(l.quotes[0].number, None);
        assert!(l.pieces.is_empty());
    }

    /// Back-to-back quotes have no empty text between them.
    #[test]
    fn adjacent_quotes_have_no_text_between() {
        assert_eq!(parse_answer("<q>a</q><q>b</q>"), vec![q("a"), q("b")]);
    }

    /// Multi-byte characters beside the tags survive intact.
    #[test]
    fn multibyte_next_to_tags() {
        assert_eq!(
            parse_answer("é<q>é</q>é"),
            vec![Piece::Text("é".into()), q("é"), Piece::Text("é".into())]
        );
    }
}
