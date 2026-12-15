//! What Einat does to the *shape* of the AI's paragraphs (D-233).
//!
//! [`crate::edits`] learns the words she changes. This learns the moves that no single word
//! shows: she deletes the closing sentence, she deletes the opening sentence, she cuts the
//! paragraph down, she breaks long sentences in two. Each move is counted against the
//! paragraphs where it could have happened (edited or approved as written), and becomes a
//! suggestion only when the Wilson lower bound of "did it / could have" is above one half,
//! the same bar as a word she changes.
//!
//! Numbers only: no text of a paragraph is kept. The rule a habit becomes is fixed in code.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::edits::{percent, wilson_lower};
use crate::text::{sentences, words};

/// A move she makes on a paragraph of the AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Habit {
    /// The paragraph's last sentence is gone, the rest mostly kept.
    DropClosing,
    /// The paragraph's first sentence is gone, the rest mostly kept.
    DropOpening,
    /// A quarter of the words or more are gone.
    Shorter,
    /// About the same words, in clearly shorter sentences.
    Split,
}

pub const HABITS: [Habit; 4] = [
    Habit::DropClosing,
    Habit::DropOpening,
    Habit::Shorter,
    Habit::Split,
];

impl Habit {
    /// The key in suggestion ids and in the stored document.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Habit::DropClosing => "drop_closing",
            Habit::DropOpening => "drop_opening",
            Habit::Shorter => "shorter",
            Habit::Split => "split",
        }
    }

    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        HABITS.into_iter().find(|h| h.key() == key)
    }

    /// The writing rule the habit becomes once she says yes. Fixed words, no content.
    #[must_use]
    pub fn rule(self) -> &'static str {
        match self {
            Habit::DropClosing => "לא לסיים פסקה במשפט מסכם שחוזר על מה שכבר נכתב בה.",
            Habit::DropOpening => "לפתוח פסקה ישר בממצא, בלי משפט הקדמה.",
            Habit::Shorter => "לכתוב בקיצור: רק מה שנדרש, בלי הרחבות.",
            Habit::Split => "לכתוב משפטים קצרים, ולפצל משפט ארוך לשניים.",
        }
    }
}

/// Fewest times before a habit is suggested.
pub const MIN_HITS: u32 = 4;
/// The lower bound of "did it / could have" a suggestion needs.
const MIN_RATE: f64 = 0.5;
/// A paragraph needs this many sentences for "the first/last one is gone" to mean anything.
const MIN_SENTENCES: usize = 3;
/// ...and this many words for "shorter".
const MIN_WORDS: usize = 25;
/// ...and sentences this long, on average, for "split".
const LONG_SENTENCE: f64 = 16.0;
/// A sentence survived when this share of its words is in one sentence of her version.
const SURVIVES: f64 = 0.6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HabitCount {
    /// Times she made the move.
    pub hits: u32,
    /// Paragraphs where she could have.
    pub seen: u32,
    #[serde(default)]
    pub dismissed: bool,
    #[serde(default)]
    pub accepted: bool,
}

/// A habit ready to show her.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitSuggestion {
    pub habit: Habit,
    pub hits: u32,
    pub seen: u32,
    /// Lower bound of how often she does it, 0 to 100.
    pub confidence: u32,
}

/// Everything learned about her moves, by habit key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Habits(BTreeMap<String, HabitCount>);

fn norms(sentence: &str) -> Vec<String> {
    words(sentence)
        .into_iter()
        .filter(|w| !w.is_masked())
        .map(|w| w.norm)
        .collect()
}

/// Whether `sentence` lives on in one of `after`'s sentences.
fn survives(sentence: &[String], after: &[HashSet<String>]) -> bool {
    if sentence.is_empty() {
        return true;
    }
    #[allow(clippy::cast_precision_loss)]
    let need = SURVIVES * sentence.len() as f64;
    after.iter().any(|a| {
        #[allow(clippy::cast_precision_loss)]
        let shared = sentence.iter().filter(|w| a.contains(*w)).count() as f64;
        shared >= need
    })
}

#[allow(clippy::cast_precision_loss)]
fn mean_len(s: &[Vec<String>]) -> f64 {
    if s.is_empty() {
        0.0
    } else {
        s.iter().map(Vec::len).sum::<usize>() as f64 / s.len() as f64
    }
}

/// For each habit the paragraph gave a chance to: whether she took it.
#[must_use]
pub fn moves(before: &str, after: &str) -> Vec<(Habit, bool)> {
    let b: Vec<Vec<String>> = sentences(before).into_iter().map(norms).collect();
    let a: Vec<Vec<String>> = sentences(after).into_iter().map(norms).collect();
    let a_sets: Vec<HashSet<String>> = a.iter().map(|s| s.iter().cloned().collect()).collect();
    let b_words: usize = b.iter().map(Vec::len).sum();
    let a_words: usize = a.iter().map(Vec::len).sum();
    let mut out = Vec::new();
    // One sentence taken off an end is that move, and not "she writes shorter".
    let mut dropped = false;
    if b.len() >= MIN_SENTENCES {
        let alive: Vec<bool> = b.iter().map(|s| survives(s, &a_sets)).collect();
        // A paragraph written anew says nothing about one sentence: most of the others must
        // still be there.
        let rest_kept = |skip: usize| {
            let others = alive.len() - 1;
            let kept = alive
                .iter()
                .enumerate()
                .filter(|(i, k)| *i != skip && **k)
                .count();
            kept * 2 > others
        };
        let last = alive.len() - 1;
        let closing = alive.last() == Some(&false) && rest_kept(last);
        let opening = alive.first() == Some(&false) && rest_kept(0);
        dropped = closing || opening;
        out.push((Habit::DropClosing, closing));
        out.push((Habit::DropOpening, opening));
    }
    #[allow(clippy::cast_precision_loss)]
    if b_words >= MIN_WORDS {
        out.push((
            Habit::Shorter,
            !dropped && (a_words as f64) <= 0.75 * b_words as f64,
        ));
    }
    #[allow(clippy::cast_precision_loss)]
    if mean_len(&b) >= LONG_SENTENCE {
        let same_size = (a_words as f64) >= 0.8 * b_words as f64;
        out.push((
            Habit::Split,
            same_size && a.len() > b.len() && mean_len(&a) <= 0.8 * mean_len(&b),
        ));
    }
    out
}

impl Habits {
    /// She edited the AI's paragraph from `before` to `after`.
    pub fn observe_edit(&mut self, before: &str, after: &str) {
        for (habit, hit) in moves(before, after) {
            let c = self.0.entry(habit.key().to_owned()).or_default();
            c.seen = c.seen.saturating_add(1);
            if hit {
                c.hits = c.hits.saturating_add(1);
            }
        }
    }

    /// She approved the AI's paragraph as it was: every move it gave a chance to was not made.
    pub fn observe_approval(&mut self, before: &str) {
        self.observe_edit(before, before);
    }

    /// The habits worth asking her about, most certain first.
    #[must_use]
    pub fn suggestions(&self) -> Vec<HabitSuggestion> {
        let mut out: Vec<(f64, HabitSuggestion)> = HABITS
            .into_iter()
            .filter_map(|habit| {
                let c = self.0.get(habit.key())?;
                let conf = wilson_lower(c.hits, c.seen);
                (!c.dismissed && !c.accepted && c.hits >= MIN_HITS && conf >= MIN_RATE).then(|| {
                    (
                        conf,
                        HabitSuggestion {
                            habit,
                            hits: c.hits,
                            seen: c.seen,
                            confidence: percent(conf),
                        },
                    )
                })
            })
            .collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.into_iter().map(|(_, s)| s).collect()
    }

    pub fn find_mut(&mut self, habit: Habit) -> Option<&mut HabitCount> {
        self.0.get_mut(habit.key())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const AI: &str = "הילד ניגש למשימות בסקרנות ושיתף פעולה לאורך המפגש. \
        ניכר קושי בהתמדה במשימות ארוכות, והוא נזקק לתיווך כדי להשלים אותן. \
        בסיכומו של דבר, מדובר בילד סקרן שמתקשה להתמיד ונזקק לתיווך.";
    const NO_CLOSING: &str = "הילד ניגש למשימות בסקרנות ושיתף פעולה לאורך המפגש. \
        ניכר קושי בהתמדה במשימות ארוכות, והוא נזקק לתיווך כדי להשלים אותן.";

    #[test]
    fn a_deleted_closing_sentence_is_the_move_and_a_rewrite_is_not() {
        let m = moves(AI, NO_CLOSING);
        assert!(m.contains(&(Habit::DropClosing, true)), "{m:?}");
        assert!(m.contains(&(Habit::DropOpening, false)), "{m:?}");
        // Written anew: nothing of the paragraph is left to say which sentence went.
        let m = moves(AI, "פסקה אחרת לגמרי שנכתבה מחדש בידי המאבחנת.");
        assert!(m.contains(&(Habit::DropClosing, false)), "{m:?}");
        assert!(m.contains(&(Habit::Shorter, true)), "{m:?}");
    }

    #[test]
    fn a_reworded_closing_sentence_is_still_there() {
        let reworded = "הילד ניגש למשימות בסקרנות ושיתף פעולה לאורך המפגש. \
            ניכר קושי בהתמדה במשימות ארוכות, והוא נזקק לתיווך כדי להשלים אותן. \
            בסיכומו של דבר, מדובר בילד סקרן שמתקשה להתמיד וזקוק לתיווך.";
        assert!(moves(AI, reworded).contains(&(Habit::DropClosing, false)));
    }

    #[test]
    fn long_sentences_broken_in_two_are_a_split_and_not_a_cut() {
        let long = "הילד ניגש למשימות בסקרנות רבה ושיתף פעולה עם הבודקת לאורך כל המפגש, אך ניכר קושי בהתמדה במשימות ארוכות והוא נזקק לתיווך צמוד כדי להשלים אותן עד הסוף.";
        let split = "הילד ניגש למשימות בסקרנות רבה ושיתף פעולה עם הבודקת לאורך כל המפגש. ניכר קושי בהתמדה במשימות ארוכות. הוא נזקק לתיווך צמוד כדי להשלים אותן עד הסוף.";
        let m = moves(long, split);
        assert!(m.contains(&(Habit::Split, true)), "{m:?}");
        assert!(m.contains(&(Habit::Shorter, false)), "{m:?}");
    }

    #[test]
    fn a_habit_is_suggested_only_when_she_does_it_most_of_the_time() {
        let mut h = Habits::default();
        for _ in 0..3 {
            h.observe_edit(AI, NO_CLOSING);
        }
        assert!(h.suggestions().is_empty(), "three times is not yet a habit");
        h.observe_edit(AI, NO_CLOSING);
        let s = h.suggestions();
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!(s[0].habit, Habit::DropClosing);
        assert_eq!((s[0].hits, s[0].seen), (4, 4));
        // Twenty paragraphs she left as they were: she mostly keeps the closing sentence.
        for _ in 0..20 {
            h.observe_approval(AI);
        }
        assert!(h.suggestions().is_empty());
    }

    #[test]
    fn an_answered_habit_is_not_asked_again() {
        let mut h = Habits::default();
        for _ in 0..5 {
            h.observe_edit(AI, NO_CLOSING);
        }
        h.find_mut(Habit::DropClosing).unwrap().dismissed = true;
        assert!(h.suggestions().is_empty());
    }

    #[test]
    fn every_habit_has_a_key_and_a_rule() {
        for h in HABITS {
            assert_eq!(Habit::from_key(h.key()), Some(h));
            assert!(h.rule().ends_with('.'));
        }
    }
}
