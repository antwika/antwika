//! The languages all that is written may be in (D-710). What is written is English, in
//! the game's data and here and there in the code; a file for each other language says
//! what each of those texts is in it, whole: a template with its `{names}` and its
//! `[one|other]` choices, and how what the code puts together is put together in it. A
//! text it has nothing for stays as it is.
//!
//! Which is spoken is kept for the thread that draws, as how large all is drawn is for
//! all: everything that writes asks here, and nothing has to hand it about.

use serde::{Deserialize, Deserializer};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A language, as its file has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Tongue {
    /// What it goes by: `ko`, as a browser and a system call it too.
    pub code: String,
    /// What it is called in itself.
    pub name: String,
    /// What is put after a word as the word ends.
    #[serde(default)]
    pub endings: Vec<Ending>,
    /// How one and how many of a thing are said, where its name is not just put in the
    /// text for all of them, by what it is called in this language: `{count}` how many.
    #[serde(default)]
    pub ones: BTreeMap<String, String>,
    #[serde(default)]
    pub manies: BTreeMap<String, String>,
    /// Each English text, and what it is in this language.
    pub texts: BTreeMap<String, String>,
}

/// An ending that goes by how the word before it ends (D-712), written `mark` in a text:
/// `closed` after a consonant, `open` after a vowel; and after an `l`, `open` too if it
/// is `soft`. In Korean `(이)가` is `이` or `가`, `(으)로` `으로` or `로`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ending {
    pub mark: String,
    pub closed: String,
    pub open: String,
    #[serde(default)]
    pub soft: bool,
}

thread_local! {
    static SPOKEN: RefCell<Option<Rc<Tongue>>> = const { RefCell::new(None) };
    static HEARD: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
}

/// A language's file.
///
/// # Errors
///
/// Text that is none.
pub fn parse_tongue(text: &str) -> Result<Tongue, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

/// Has all be written in `tongue` from now on, by this thread; in English, of none.
pub fn speak(tongue: Option<Rc<Tongue>>) {
    SPOKEN.set(tongue);
}

/// The language that is spoken, if it is not English.
#[must_use]
pub fn spoken() -> Option<Rc<Tongue>> {
    SPOKEN.with_borrow(Clone::clone)
}

/// `text` in the language that is spoken; as it is, if there is nothing for it.
#[must_use]
pub fn say(text: &str) -> String {
    HEARD.with_borrow_mut(|heard| heard.as_mut().map(|heard| heard.insert(text.to_string())));
    SPOKEN.with_borrow(|tongue| {
        let said = tongue.as_ref().and_then(|tongue| tongue.texts.get(text));
        said.map_or_else(|| text.to_string(), Clone::clone)
    })
}

/// `text` in the language that is spoken, each of `with` put for its name in braces.
#[must_use]
pub fn fill(text: &str, with: &[(&str, &str)]) -> String {
    let filled = with.iter().fold(say(text), |text, (key, value)| {
        text.replace(&format!("{{{key}}}"), value)
    });
    settle(filled)
}

/// `name` as one of it, or as `count` of it, if the language has a way of its own.
#[must_use]
pub fn counted(name: &str, count: i64) -> Option<String> {
    let tongue = spoken()?;
    let ways = if count == 1 {
        &tongue.ones
    } else {
        &tongue.manies
    };
    let way = ways.get(name)?;
    Some(way.replace("{count}", &count.to_string()))
}

/// `text` with each of the language's endings as the word before it asks for: of a text
/// whose words are all put in.
#[must_use]
pub fn settle(text: String) -> String {
    let tongue = spoken().filter(|tongue| !tongue.endings.is_empty());
    let Some(tongue) = tongue.filter(|_| text.contains('(')) else {
        return text;
    };
    let mut told = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find('(') {
        told.push_str(&rest[..at]);
        rest = &rest[at..];
        let ending = tongue.endings.iter().find(|it| rest.starts_with(&it.mark));
        let Some(ending) = ending else {
            told.push('(');
            rest = &rest[1..];
            continue;
        };
        let end = end(&told);
        let open = end == End::Open || (end == End::Soft && ending.soft);
        told.push_str(if open { &ending.open } else { &ending.closed });
        rest = &rest[ending.mark.len()..];
    }
    told.push_str(rest);
    told
}

/// How a word ends, as it is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// On a vowel, on an `l`, or on another consonant.
    Open,
    Soft,
    Closed,
}

/// How `text` ends, be it in Hangul, in figures or in Latin letters, whatever quotes and
/// brackets come after.
fn end(text: &str) -> End {
    let last = text
        .chars()
        .rev()
        .find(|it| it.is_alphanumeric() || *it == '%');
    match last.map(|last| last.to_ascii_lowercase()) {
        // A syllable is made of its first sound, its vowel, and the last of 28, the
        // first of which is none and the ninth the `l`.
        Some(last @ '가'..='힣') => match (u32::from(last) - 0xac00) % 28 {
            0 => End::Open,
            8 => End::Soft,
            _ => End::Closed,
        },
        // As figures are read: il, chil and pal; sam, yuk, and ten and a hundred.
        Some('1' | '7' | '8' | 'l') => End::Soft,
        Some('0' | '3' | '6' | 'b' | 'k' | 'm' | 'n' | 'p' | 'g') => End::Closed,
        _ => End::Open,
    }
}

/// What `make` asks to be said, each text as it is in English.
pub fn heard<T>(make: impl FnOnce() -> T) -> (T, BTreeSet<String>) {
    HEARD.set(Some(BTreeSet::new()));
    let made = make();
    (made, HEARD.take().unwrap_or_default())
}

/// Something of texts that are said: read of a file, each is at once in the language
/// that is spoken.
pub(crate) trait Said {
    fn said(self) -> Self;
}

impl Said for String {
    fn said(self) -> Self {
        // Nothing, or a mark, is the same in all.
        if self.is_empty() { self } else { say(&self) }
    }
}

impl<T: Said> Said for Vec<T> {
    fn said(self) -> Self {
        self.into_iter().map(Said::said).collect()
    }
}

/// By a name that is not said.
impl<T: Said> Said for BTreeMap<String, T> {
    fn said(self) -> Self {
        let all = self.into_iter();
        all.map(|(name, it)| (name, it.said())).collect()
    }
}

/// Of what has a name that is not said, or a number, the rest.
impl Said for (u32, String) {
    fn said(self) -> Self {
        self.last()
    }
}

impl Said for (String, String) {
    fn said(self) -> Self {
        self.last()
    }
}

/// What a sort of thing is called, and what is said of it.
impl Said for (String, Vec<String>) {
    fn said(self) -> Self {
        self.last().first()
    }
}

/// What is counted under a name, and of what.
impl Said for (String, String, Vec<u32>) {
    fn said(self) -> Self {
        (self.0, self.1.said(), self.2)
    }
}

/// For a field that is said.
pub(crate) fn told<'de, D: Deserializer<'de>, T: Deserialize<'de> + Said>(
    from: D,
) -> Result<T, D::Error> {
    T::deserialize(from).map(Said::said)
}

/// For one whose last is said, the others being names and numbers.
pub(crate) fn last<'de, D: Deserializer<'de>, T: Deserialize<'de> + Last>(
    from: D,
) -> Result<T, D::Error> {
    T::deserialize(from).map(Last::last)
}

/// And for one whose first is.
pub(crate) fn first<'de, D: Deserializer<'de>, T: Deserialize<'de> + First>(
    from: D,
) -> Result<T, D::Error> {
    T::deserialize(from).map(First::first)
}

pub(crate) trait Last {
    fn last(self) -> Self;
}

pub(crate) trait First {
    fn first(self) -> Self;
}

impl<T: Last> Last for Vec<T> {
    fn last(self) -> Self {
        self.into_iter().map(Last::last).collect()
    }
}

impl<T: Last> Last for Option<T> {
    fn last(self) -> Self {
        self.map(Last::last)
    }
}

impl<T: Last> Last for BTreeMap<String, T> {
    fn last(self) -> Self {
        let all = self.into_iter();
        all.map(|(name, it)| (name, it.last())).collect()
    }
}

impl<A, B: Said> Last for (A, B) {
    fn last(self) -> Self {
        (self.0, self.1.said())
    }
}

impl<A, B, C: Said> Last for (A, B, C) {
    fn last(self) -> Self {
        (self.0, self.1, self.2.said())
    }
}

impl<A, B, C, D: Said> Last for (A, B, C, D) {
    fn last(self) -> Self {
        (self.0, self.1, self.2, self.3.said())
    }
}

impl<T: First> First for Vec<T> {
    fn first(self) -> Self {
        self.into_iter().map(First::first).collect()
    }
}

impl<A: Said, B> First for (A, B) {
    fn first(self) -> Self {
        (self.0.said(), self.1)
    }
}

impl<A: Said, B, C> First for (A, B, C) {
    fn first(self) -> Self {
        (self.0.said(), self.1, self.2)
    }
}

impl<A: Said, B, C, D> First for (A, B, C, D) {
    fn first(self) -> Self {
        (self.0.said(), self.1, self.2, self.3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KO: &str = r#"(
        code: "ko", name: "한국어",
        endings: [
            (mark: "(이)가", closed: "이", open: "가"),
            (mark: "(으)로", closed: "으로", open: "로", soft: true),
        ],
        ones: {"빵": "빵 한 덩이"}, manies: {"빵": "빵 {count}덩이"},
        texts: {"{who} goes to {to}.": "{who}(이)가 {to}(으)로 가요 (정말)."},
    )"#;

    #[test]
    fn a_text_is_said_in_the_language_spoken_its_endings_as_the_words_ask() {
        // D-710, D-712.
        let goes = |who: &str, to: &str| fill("{who} goes to {to}.", &[("who", who), ("to", to)]);
        assert_eq!(goes("Dorna", "3"), "Dorna goes to 3.");
        assert_eq!((spoken(), counted("빵", 1)), (None, None));
        speak(Some(Rc::new(parse_tongue(KO).unwrap())));
        for (who, to, said) in [
            ("도르나", "우물", "도르나가 우물로 가요 (정말)."),
            ("토르군", "숲", "토르군이 숲으로 가요 (정말)."),
            ("\"에길\"", "12", "\"에길\"이 12로 가요 (정말)."),
            ("Kili", "90%", "Kili가 90%로 가요 (정말)."),
            ("도르나", "1", "도르나가 1로 가요 (정말)."),
            ("Thrain", "10", "Thrain이 10으로 가요 (정말)."),
        ] {
            assert_eq!(goes(who, to), said);
        }
        // What it has nothing for is as it was; and a name may be counted its own way.
        assert_eq!(say("a rock"), "a rock");
        assert_eq!(counted("빵", 1).unwrap(), "빵 한 덩이");
        assert_eq!(counted("빵", 3).unwrap(), "빵 3덩이");
        assert_eq!(counted("돌", 3), None);
        assert_eq!(spoken().unwrap().name, "한국어");
        speak(None);
        assert_eq!(goes("도르나", "숲"), "도르나 goes to 숲.");
        assert!(parse_tongue("(").is_err());
    }

    #[test]
    fn what_is_asked_to_be_said_is_heard() {
        let (made, heard) = heard(|| vec![String::from("rock"), String::new()].said());
        assert_eq!(made, ["rock", ""]);
        assert_eq!(heard, BTreeSet::from(["rock".to_string()]));
    }
}
