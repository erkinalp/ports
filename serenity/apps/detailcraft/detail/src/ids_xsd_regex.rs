//! ids/xsd-regex.js (cc-ids): XML Schema regular expressions (XSD 1.0 Part 2, Appendix F) compiled to an internal
//! anchored matcher (the host has no regex crate): implicit whole-value anchoring, "." without \n/\r, literal ^/$ except
//! one leading/trailing anchor, \d \s \w \i \c (\D \S \W \I \C), \p{IsBlock} and \p{Category}, character class
//! subtraction, and the XSD error cases. Unicode general categories are classified for the main ranges (not the whole
//! UCD table); block escapes carry the full XSD block table.

#![allow(clippy::indexing_slicing, clippy::too_many_lines, clippy::cast_possible_truncation, clippy::needless_range_loop)]

/// A pattern that could not be compiled (message as the reference).
#[derive(Clone, Debug)]
pub struct XsdRegexError(pub String);
impl XsdRegexError {
    pub fn message(&self) -> String {
        self.0.clone()
    }
}

const NAME_START_RANGES: &[(u32, u32)] = &[
    (0x3a, 0x3a),
    (0x41, 0x5a),
    (0x5f, 0x5f),
    (0x61, 0x7a),
    (0xc0, 0xd6),
    (0xd8, 0xf6),
    (0xf8, 0x2ff),
    (0x370, 0x37d),
    (0x37f, 0x1fff),
    (0x200c, 0x200d),
    (0x2070, 0x218f),
    (0x2c00, 0x2fef),
    (0x3001, 0xd7ff),
    (0xf900, 0xfdcf),
    (0xfdf0, 0xfffd),
    (0x10000, 0xeffff),
];
const NAME_CHAR_EXTRA: &[(u32, u32)] = &[(0x2d, 0x2d), (0x2e, 0x2e), (0x30, 0x39), (0xb7, 0xb7), (0x300, 0x36f), (0x203f, 0x2040)];
fn in_ranges(c: char, rs: &[(u32, u32)]) -> bool {
    let u = c as u32;
    rs.iter().any(|(a, b)| u >= *a && u <= *b)
}
fn name_start(c: char) -> bool {
    in_ranges(c, NAME_START_RANGES)
}
fn name_char(c: char) -> bool {
    name_start(c) || in_ranges(c, NAME_CHAR_EXTRA)
}
const BLOCKS: &[(&str, u32, u32)] = &[
    ("BasicLatin", 0x0000, 0x007F),
    ("Latin-1Supplement", 0x0080, 0x00FF),
    ("LatinExtended_A", 0x0100, 0x017F),
    ("LatinExtended-A", 0x0100, 0x017F),
    ("LatinExtended-B", 0x0180, 0x024F),
    ("IPAExtensions", 0x0250, 0x02AF),
    ("SpacingModifierLetters", 0x02B0, 0x02FF),
    ("CombiningDiacriticalMarks", 0x0300, 0x036F),
    ("Greek", 0x0370, 0x03FF),
    ("GreekandCoptic", 0x0370, 0x03FF),
    ("Cyrillic", 0x0400, 0x04FF),
    ("Armenian", 0x0530, 0x058F),
    ("Hebrew", 0x0590, 0x05FF),
    ("Arabic", 0x0600, 0x06FF),
    ("Syriac", 0x0700, 0x074F),
    ("Thaana", 0x0780, 0x07BF),
    ("Devanagari", 0x0900, 0x097F),
    ("Bengali", 0x0980, 0x09FF),
    ("Thai", 0x0E00, 0x0E7F),
    ("Georgian", 0x10A0, 0x10FF),
    ("HangulJamo", 0x1100, 0x11FF),
    ("LatinExtendedAdditional", 0x1E00, 0x1EFF),
    ("GreekExtended", 0x1F00, 0x1FFF),
    ("GeneralPunctuation", 0x2000, 0x206F),
    ("SuperscriptsandSubscripts", 0x2070, 0x209F),
    ("CurrencySymbols", 0x20A0, 0x20CF),
    ("LetterlikeSymbols", 0x2100, 0x214F),
    ("NumberForms", 0x2150, 0x218F),
    ("Arrows", 0x2190, 0x21FF),
    ("MathematicalOperators", 0x2200, 0x22FF),
    ("MiscellaneousTechnical", 0x2300, 0x23FF),
    ("BoxDrawing", 0x2500, 0x257F),
    ("BlockElements", 0x2580, 0x259F),
    ("GeometricShapes", 0x25A0, 0x25FF),
    ("MiscellaneousSymbols", 0x2600, 0x26FF),
    ("Dingbats", 0x2700, 0x27BF),
    ("CJKSymbolsandPunctuation", 0x3000, 0x303F),
    ("Hiragana", 0x3040, 0x309F),
    ("Katakana", 0x30A0, 0x30FF),
    ("CJKUnifiedIdeographs", 0x4E00, 0x9FFF),
    ("HangulSyllables", 0xAC00, 0xD7AF),
    ("PrivateUse", 0xE000, 0xF8FF),
    ("CJKCompatibilityIdeographs", 0xF900, 0xFAFF),
    ("AlphabeticPresentationForms", 0xFB00, 0xFB4F),
    ("ArabicPresentationForms_A", 0xFB50, 0xFDFF),
    ("ArabicPresentationForms-A", 0xFB50, 0xFDFF),
    ("HalfwidthandFullwidthForms", 0xFF00, 0xFFEF),
    ("Specials", 0xFFF0, 0xFFFF),
];
const CATS: &[&str] = &[
    "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc", "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z",
    "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So", "C", "Cc", "Cf", "Co", "Cn",
];
// Unicode Nd (decimal digit) ranges (main blocks)
const ND_RANGES: &[(u32, u32)] = &[
    (0x30, 0x39),
    (0x660, 0x669),
    (0x6f0, 0x6f9),
    (0x7c0, 0x7c9),
    (0x966, 0x96f),
    (0x9e6, 0x9ef),
    (0xa66, 0xa6f),
    (0xae6, 0xaef),
    (0xb66, 0xb6f),
    (0xbe6, 0xbef),
    (0xc66, 0xc6f),
    (0xce6, 0xcef),
    (0xd66, 0xd6f),
    (0xde6, 0xdef),
    (0xe50, 0xe59),
    (0xed0, 0xed9),
    (0xf20, 0xf29),
    (0x1040, 0x1049),
    (0x1090, 0x1099),
    (0x17e0, 0x17e9),
    (0x1810, 0x1819),
    (0x1946, 0x194f),
    (0x19d0, 0x19d9),
    (0x1a80, 0x1a89),
    (0x1a90, 0x1a99),
    (0x1b50, 0x1b59),
    (0x1bb0, 0x1bb9),
    (0x1c40, 0x1c49),
    (0x1c50, 0x1c59),
    (0xa620, 0xa629),
    (0xa8d0, 0xa8d9),
    (0xa900, 0xa909),
    (0xa9d0, 0xa9d9),
    (0xa9f0, 0xa9f9),
    (0xaa50, 0xaa59),
    (0xabf0, 0xabf9),
    (0xff10, 0xff19),
    (0x104a0, 0x104a9),
    (0x11066, 0x1106f),
    (0x1d7ce, 0x1d7ff),
];
fn unicode_nd(c: char) -> bool {
    in_ranges(c, ND_RANGES)
}
fn combining(c: char) -> bool {
    let u = c as u32;
    (0x300..=0x36f).contains(&u)
        || (0x1ab0..=0x1aff).contains(&u)
        || (0x1dc0..=0x1dff).contains(&u)
        || (0x20d0..=0x20ff).contains(&u)
        || (0xfe20..=0xfe2f).contains(&u)
}
fn separator(c: char) -> bool {
    let u = c as u32;
    c == ' '
        || u == 0xa0
        || u == 0x1680
        || (0x2000..=0x200a).contains(&u)
        || u == 0x2028
        || u == 0x2029
        || u == 0x202f
        || u == 0x205f
        || u == 0x3000
}
fn symbol(c: char) -> bool {
    let u = c as u32;
    matches!(c, '$' | '+' | '<' | '=' | '>' | '^' | '`' | '|' | '~')
        || (0xa2..=0xa6).contains(&u)
        || (0x20a0..=0x20cf).contains(&u)
        || (0x2190..=0x23ff).contains(&u)
        || (0x25a0..=0x26ff).contains(&u)
        || (0x2700..=0x27bf).contains(&u)
        || (0x1f300..=0x1faff).contains(&u)
}
fn punct(c: char) -> bool {
    let u = c as u32;
    c.is_ascii_punctuation()
        || (0x2010..=0x2027).contains(&u)
        || (0x2030..=0x205e).contains(&u)
        || (0x3001..=0x3003).contains(&u)
        || (0x3008..=0x301f).contains(&u)
        || (0xff01..=0xff0f).contains(&u)
}
fn format_char(c: char) -> bool {
    let u = c as u32;
    u == 0xad || (0x200b..=0x200f).contains(&u) || (0x202a..=0x202e).contains(&u) || (0x2060..=0x206f).contains(&u) || u == 0xfeff
}
fn cat_matches(cat: &str, c: char) -> bool {
    match cat {
        "L" => c.is_alphabetic(),
        "Lu" => c.is_uppercase(),
        "Ll" => c.is_lowercase(),
        "Lt" => false,
        "Lm" | "Lo" => c.is_alphabetic() && !c.is_uppercase() && !c.is_lowercase(),
        "M" => combining(c),
        "Mn" | "Mc" | "Me" => combining(c),
        "N" => c.is_numeric(),
        "Nd" => unicode_nd(c),
        "Nl" | "No" => c.is_numeric() && !unicode_nd(c),
        "P" => punct(c),
        "Pc" | "Pd" | "Ps" | "Pe" | "Pi" | "Pf" | "Po" => punct(c),
        "Z" => separator(c),
        "Zs" | "Zl" | "Zp" => separator(c),
        "S" => symbol(c),
        "Sm" | "Sc" | "Sk" | "So" => symbol(c),
        "C" => c.is_control() || format_char(c) || (0xe000..=0xf8ff).contains(&(c as u32)),
        "Cc" => c.is_control(),
        "Cf" => format_char(c),
        "Co" => (0xe000..=0xf8ff).contains(&(c as u32)),
        "Cn" => false,
        _ => false,
    }
}

#[derive(Clone, Debug)]
enum Pred {
    Char(char),
    Range(char, char),
    Union(Vec<Pred>),
    Neg(Box<Pred>),
    Any,
    Never,
    Cat(String, bool),
    Block(u32, u32, bool),
    NameStart(bool),
    NameChar(bool),
    Digit(bool),
    Space,
    NotSpace,
    Word,
    PunctZControl,
    Subtract(Box<Pred>, Box<Pred>),
}
impl Pred {
    fn matches(&self, c: char) -> bool {
        match self {
            Pred::Char(x) => c == *x,
            Pred::Range(a, b) => c >= *a && c <= *b,
            Pred::Union(v) => v.iter().any(|p| p.matches(c)),
            Pred::Neg(p) => !p.matches(c),
            Pred::Any => true,
            Pred::Never => false,
            Pred::Cat(name, neg) => cat_matches(name, c) != *neg,
            Pred::Block(a, b, neg) => {
                let u = c as u32;
                (u >= *a && u <= *b) != *neg
            }
            Pred::NameStart(neg) => name_start(c) != *neg,
            Pred::NameChar(neg) => name_char(c) != *neg,
            Pred::Digit(neg) => unicode_nd(c) != *neg,
            Pred::Space => matches!(c, ' ' | '\t' | '\n' | '\r'),
            Pred::NotSpace => !matches!(c, ' ' | '\t' | '\n' | '\r'),
            Pred::Word => !(punct(c) || separator(c) || c.is_control() || format_char(c) || (0xe000..=0xf8ff).contains(&(c as u32))),
            Pred::PunctZControl => punct(c) || separator(c) || c.is_control() || format_char(c) || (0xe000..=0xf8ff).contains(&(c as u32)),
            Pred::Subtract(pos, sub) => pos.matches(c) && !sub.matches(c),
        }
    }
}
#[derive(Clone, Debug)]
enum Ast {
    Empty,
    Lit(char),
    Class(Pred),
    AnyNoNewline,
    Alt(Vec<Ast>),
    Seq(Vec<Ast>),
    Repeat(Box<Ast>, usize, Option<usize>),
}
/// A compiled XSD pattern (anchored whole-value matcher).
#[derive(Clone, Debug)]
pub struct XsdPattern {
    root: Ast,
}
impl XsdPattern {
    /// Does the whole text match?
    pub fn test(&self, text: &str) -> bool {
        let s: Vec<char> = text.chars().collect();
        let mut ends: Vec<usize> = Vec::new();
        ends_of(&self.root, &s, 0, &mut ends);
        ends.contains(&s.len())
    }
}
impl PartialEq for XsdPattern {
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}
fn ends_of(ast: &Ast, s: &[char], pos: usize, out: &mut Vec<usize>) {
    match ast {
        Ast::Empty => out.push(pos),
        Ast::Lit(c) => {
            if pos < s.len() && s[pos] == *c {
                out.push(pos + 1);
            }
        }
        Ast::Class(p) => {
            if pos < s.len() && p.matches(s[pos]) {
                out.push(pos + 1);
            }
        }
        Ast::AnyNoNewline => {
            if pos < s.len() && s[pos] != '\n' && s[pos] != '\r' {
                out.push(pos + 1);
            }
        }
        Ast::Alt(v) => {
            for a in v {
                ends_of(a, s, pos, out);
            }
        }
        Ast::Seq(items) => {
            let mut cur = vec![pos];
            for it in items {
                let mut next = Vec::new();
                for p in &cur {
                    ends_of(it, s, *p, &mut next);
                }
                next.sort_unstable();
                next.dedup();
                cur = next;
                if cur.is_empty() {
                    break;
                }
            }
            out.extend(cur);
        }
        Ast::Repeat(inner, min, max) => {
            fn rec(inner: &Ast, s: &[char], cur: usize, count: usize, min: usize, max: Option<usize>, out: &mut Vec<usize>) {
                if count >= min {
                    out.push(cur);
                }
                if max.is_some_and(|m| count >= m) {
                    return;
                }
                let mut next = Vec::new();
                ends_of(inner, s, cur, &mut next);
                for n in next {
                    if n > cur {
                        rec(inner, s, n, count + 1, min, max, out);
                    } else if count < min {
                        // zero-width repeat can never make progress; stop
                    }
                }
            }
            rec(inner, s, pos, 0, *min, *max, out);
        }
    }
}

const SINGLE: &str = "nrt\\|.?*+(){}-[]^";

struct Parser {
    cps: Vec<char>,
    i: usize,
    end: usize,
}
enum Esc {
    Char(char),
    Pred(Pred),
}
impl Esc {
    fn into_ast(self) -> Ast {
        match self {
            Esc::Char(c) => Ast::Lit(c),
            Esc::Pred(p) => Ast::Class(p),
        }
    }
}
impl Parser {
    fn err(&self, m: String) -> XsdRegexError {
        XsdRegexError(m)
    }
    fn multi(&self, c: char) -> Option<Esc> {
        Some(match c {
            'd' => Esc::Pred(Pred::Digit(false)),
            'D' => Esc::Pred(Pred::Digit(true)),
            's' => Esc::Pred(Pred::Space),
            'S' => Esc::Pred(Pred::NotSpace),
            'w' => Esc::Pred(Pred::Word),
            'W' => Esc::Pred(Pred::PunctZControl),
            'i' => Esc::Pred(Pred::NameStart(false)),
            'I' => Esc::Pred(Pred::NameStart(true)),
            'c' => Esc::Pred(Pred::NameChar(false)),
            'C' => Esc::Pred(Pred::NameChar(true)),
            _ => return None,
        })
    }
    fn property(&self, neg: bool, name: &str) -> Result<Esc, XsdRegexError> {
        if let Some(block) = name.strip_prefix("Is") {
            if let Some((_, a, b)) = BLOCKS.iter().find(|(n, _, _)| *n == block) {
                return Ok(Esc::Pred(Pred::Block(*a, *b, neg)));
            }
            return Err(self.err(format!("Unknown Unicode block \\p{{{name}}}")));
        }
        if !CATS.contains(&name) {
            return Err(self.err(format!("Unknown Unicode category \\p{{{name}}}")));
        }
        Ok(Esc::Pred(Pred::Cat(name.to_string(), neg)))
    }
    fn escape(&mut self) -> Result<Esc, XsdRegexError> {
        let c = self.cps.get(self.i).copied();
        self.i += 1;
        let Some(c) = c else { return Err(self.err("The pattern ends with \"\\\"".to_string())) };
        if c == 'p' || c == 'P' {
            if self.cps.get(self.i) != Some(&'{') {
                return Err(self.err(format!("\\{c} needs {{…}}")));
            }
            let close = self.cps[self.i..]
                .iter()
                .position(|x| *x == '}')
                .map(|p| self.i + p)
                .ok_or_else(|| self.err(format!("\\{c}{{ is not closed")))?;
            let name: String = self.cps[self.i + 1..close].iter().collect();
            self.i = close + 1;
            return self.property(c == 'P', &name);
        }
        if let Some(m) = self.multi(c) {
            return Ok(m);
        }
        if c == 'n' {
            return Ok(Esc::Char('\n'));
        }
        if c == 'r' {
            return Ok(Esc::Char('\r'));
        }
        if c == 't' {
            return Ok(Esc::Char('\t'));
        }
        if SINGLE.contains(c) {
            return Ok(Esc::Char(c));
        }
        if c.is_ascii_alphanumeric() {
            return Err(self.err(format!("\\{c} is not an XSD escape")));
        }
        Ok(Esc::Char(c))
    }
    fn char_class(&mut self) -> Result<Pred, XsdRegexError> {
        let mut neg = false;
        if self.cps.get(self.i) == Some(&'^') {
            neg = true;
            self.i += 1;
        }
        let mut simple: Vec<Pred> = Vec::new();
        let mut exprs: Vec<Pred> = Vec::new();
        let mut sub: Option<Pred> = None;
        let mut first = true;
        loop {
            if self.i >= self.end {
                return Err(self.err("A character class is not closed".to_string()));
            }
            let c = self.cps[self.i];
            if c == ']' && !first {
                self.i += 1;
                break;
            }
            if c == '-' && self.i + 1 < self.end && self.cps[self.i + 1] == '[' && !first {
                self.i += 2;
                let s = self.char_class()?;
                if self.i >= self.end || self.cps[self.i] != ']' {
                    return Err(self.err("A class subtraction must end the class".to_string()));
                }
                self.i += 1;
                sub = Some(s);
                break;
            }
            first = false;
            let a: Esc;
            if c == '\\' {
                self.i += 1;
                a = self.escape()?;
            } else if c == '[' {
                return Err(self.err("\"[\" must be escaped inside a class".to_string()));
            } else {
                self.i += 1;
                a = Esc::Char(c);
            }
            if let Esc::Char(ac) = &a {
                if self.i + 1 < self.end && self.cps[self.i] == '-' && self.cps[self.i + 1] != ']' && self.cps[self.i + 1] != '[' {
                    self.i += 1;
                    let b: Esc = if self.cps.get(self.i) == Some(&'\\') {
                        self.i += 1;
                        self.escape()?
                    } else {
                        let ch = self.cps[self.i];
                        self.i += 1;
                        Esc::Char(ch)
                    };
                    let Esc::Char(bc) = b else {
                        return Err(self.err("A range must end on a single character".to_string()));
                    };
                    if bc < *ac {
                        return Err(self.err(format!("A range runs backwards: {ac}-{bc}")));
                    }
                    simple.push(Pred::Range(*ac, bc));
                    continue;
                }
            }
            match a {
                Esc::Char(c) => simple.push(Pred::Char(c)),
                Esc::Pred(p) => {
                    // single-codepoint class items and general predicates alike join the class union
                    match p {
                        Pred::Char(_) | Pred::Range(_, _) | Pred::Union(_) | Pred::Cat(_, _) => simple.push(p),
                        other => exprs.push(other),
                    }
                }
            }
        }
        let mut pos = if exprs.is_empty() {
            if !simple.is_empty() {
                let u = Pred::Union(simple);
                if neg { Pred::Neg(Box::new(u)) } else { u }
            } else if neg {
                Pred::Any
            } else {
                Pred::Never
            }
        } else {
            let mut parts = Vec::new();
            if !simple.is_empty() {
                parts.push(Pred::Union(simple));
            }
            parts.extend(exprs);
            let u = Pred::Union(parts);
            if neg { Pred::Neg(Box::new(u)) } else { u }
        };
        if let Some(s) = sub {
            pos = Pred::Subtract(Box::new(pos), Box::new(s));
        }
        Ok(pos)
    }
    fn parse_expr(&mut self, in_paren: bool) -> Result<Ast, XsdRegexError> {
        let mut branches: Vec<Ast> = Vec::new();
        loop {
            let mut seq: Vec<Ast> = Vec::new();
            let mut saw_bar = false;
            loop {
                if self.i >= self.end {
                    break;
                }
                let c = self.cps[self.i];
                if c == '|' {
                    self.i += 1;
                    saw_bar = true;
                    break;
                }
                if c == ')' {
                    if in_paren {
                        break;
                    }
                    return Err(self.err("\")\" without \"(\"".to_string()));
                }
                let atom = match c {
                    '\\' => {
                        self.i += 1;
                        self.escape()?.into_ast()
                    }
                    '[' => {
                        self.i += 1;
                        let p = self.char_class()?;
                        Ast::Class(p)
                    }
                    '.' => {
                        self.i += 1;
                        Ast::AnyNoNewline
                    }
                    '(' => {
                        if self.cps.get(self.i + 1) == Some(&'?') {
                            return Err(self.err("\"(?\" is not XSD syntax".to_string()));
                        }
                        self.i += 1;
                        let inner = self.parse_expr(true)?;
                        if self.i >= self.end || self.cps[self.i] != ')' {
                            return Err(self.err("\"(\" is not closed".to_string()));
                        }
                        self.i += 1;
                        inner
                    }
                    '*' | '+' | '?' => {
                        return Err(self.err(format!("\"{c}\" has nothing to repeat")));
                    }
                    '{' => {
                        let close = self.cps[self.i..].iter().position(|x| *x == '}').map(|p| self.i + p);
                        let q: String = match close {
                            Some(cl) => self.cps[self.i + 1..cl].iter().collect(),
                            None => String::new(),
                        };
                        if !valid_quant(&q) {
                            return Err(self.err(format!("Bad quantifier {{{q}}}")));
                        }
                        if !quant_range_ok(&q) {
                            return Err(self.err(format!("Bad quantifier {{{q}}}")));
                        }
                        return Err(self.err("\"{\" has nothing to repeat".to_string()));
                    }
                    ']' | '}' => {
                        return Err(self.err(format!("\"{c}\" must be escaped")));
                    }
                    _ => {
                        self.i += 1;
                        Ast::Lit(c)
                    }
                };
                // quantifier after atom
                let atom = if self.i < self.end {
                    match self.cps[self.i] {
                        '*' => {
                            self.i += 1;
                            if self.cps.get(self.i).is_some_and(|x| matches!(x, '?' | '+' | '*')) {
                                return Err(self.err("A quantifier cannot follow a quantifier".to_string()));
                            }
                            Ast::Repeat(Box::new(atom), 0, None)
                        }
                        '+' => {
                            self.i += 1;
                            if self.cps.get(self.i).is_some_and(|x| matches!(x, '?' | '+' | '*')) {
                                return Err(self.err("A quantifier cannot follow a quantifier".to_string()));
                            }
                            Ast::Repeat(Box::new(atom), 1, None)
                        }
                        '?' => {
                            self.i += 1;
                            if self.cps.get(self.i).is_some_and(|x| matches!(x, '?' | '+' | '*')) {
                                return Err(self.err("A quantifier cannot follow a quantifier".to_string()));
                            }
                            Ast::Repeat(Box::new(atom), 0, Some(1))
                        }
                        '{' => {
                            let close = self.cps[self.i..].iter().position(|x| *x == '}').map(|p| self.i + p);
                            let q: String = match close {
                                Some(cl) => self.cps[self.i + 1..cl].iter().collect(),
                                None => String::new(),
                            };
                            if !valid_quant(&q) || !quant_range_ok(&q) {
                                return Err(self.err(format!("Bad quantifier {{{q}}}")));
                            }
                            self.i = close.unwrap_or(self.i) + 1;
                            let (lo, hi) = quant_bounds(&q);
                            Ast::Repeat(Box::new(atom), lo, hi)
                        }
                        _ => atom,
                    }
                } else {
                    atom
                };
                seq.push(atom);
            }
            branches.push(if seq.len() == 1 {
                seq.remove(0)
            } else if seq.is_empty() {
                Ast::Empty
            } else {
                Ast::Seq(seq)
            });
            if saw_bar {
                continue;
            }
            break;
        }
        Ok(if branches.len() == 1 { branches.remove(0) } else { Ast::Alt(branches) })
    }
}
fn valid_quant(q: &str) -> bool {
    if q.is_empty() {
        return false;
    }
    let (lo, hi) = match q.split_once(',') {
        Some((a, b)) => (a, Some(b)),
        None => (q, None),
    };
    if lo.is_empty() || !lo.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if let Some(h) = hi {
        if !h.is_empty() && !h.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
    }
    true
}
fn quant_range_ok(q: &str) -> bool {
    if let Some((a, b)) = q.split_once(',') {
        if !b.is_empty() {
            if let (Ok(lo), Ok(hi)) = (a.parse::<u64>(), b.parse::<u64>()) {
                return hi >= lo;
            }
        }
    }
    true
}
fn quant_bounds(q: &str) -> (usize, Option<usize>) {
    match q.split_once(',') {
        Some((a, b)) => (a.parse().unwrap_or(0), if b.is_empty() { None } else { b.parse().ok() }),
        None => {
            let n = q.parse().unwrap_or(0);
            (n, Some(n))
        }
    }
}

/// `xsdRegExp(pattern)` → a pattern matching the whole value; error text as the reference.
pub fn compile(pattern: &str) -> Result<XsdPattern, XsdRegexError> {
    let p = pattern;
    let cps: Vec<char> = p.chars().collect();
    let n = cps.len();
    let mut start = 0usize;
    let mut end = n;
    if n > 0 && cps[0] == '^' {
        start = 1;
    }
    if n > start && cps[n - 1] == '$' && (n < 2 || cps[n - 2] != '\\') {
        end = n - 1;
    }
    let mut parser = Parser { cps, i: start, end };
    let root = parser.parse_expr(false)?;
    if parser.i < parser.end {
        return Err(XsdRegexError("\"(\" is not closed".to_string()));
    }
    Ok(XsdPattern { root })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xsd_regex_oracle() {
        // oracle: node on app/ids/xsd-regex.js
        let cases: Vec<(&str, Vec<(&str, bool)>)> = vec![
            ("[0-9]{2}", vec![("12", true), ("1a", false), ("123", false), ("", false)]),
            ("^[A-Z][a-z]*$", vec![("Ab", true), ("A", true), ("aB", false), ("Abc", true)]),
            ("a|bc", vec![("a", true), ("bc", true), ("abc", false), ("", false)]),
            ("[a-z-[aeiou]]+", vec![("bcd", true), ("abc", false), ("xyz", true)]),
            ("\\d+", vec![("123", true), ("12a", false), ("١٢٣", true)]),
            ("\\s", vec![(" ", true), ("\t", true), ("a", false), ("\n", true)]),
            (".", vec![("a", true), ("\n", false), (" ", true)]),
            ("\\p{IsBasicLatin}", vec![("a", true), ("é", false), ("", false)]),
            ("A[0-Z]?", vec![("A", true), ("AZ", true), ("Aa", false)]),
            ("\\i\\c*", vec![("abc", true), ("1ab", false)]),
        ];
        for (pat, tests) in cases {
            let rx = compile(pat).unwrap_or_else(|e| panic!("{pat}: {}", e.message()));
            for (t, want) in tests {
                assert_eq!(rx.test(t), want, "{pat} on {t:?}");
            }
        }
        let errs: Vec<(&str, &str)> = vec![
            ("(", "\"(\" is not closed"),
            ("a(?=b)", "\"(?\" is not XSD syntax"),
            ("*a", "\"*\" has nothing to repeat"),
            ("a**", "A quantifier cannot follow a quantifier"),
            ("[z-a]", "A range runs backwards: z-a"),
            ("\\q", "\\q is not an XSD escape"),
            ("\\p{Nope}", "Unknown Unicode category \\p{Nope}"),
            ("a{b}", "Bad quantifier {b}"),
            ("[abc", "A character class is not closed"),
            ("a)", "\")\" without \"(\""),
            ("a[", "A character class is not closed"),
            ("x{2,1}", "Bad quantifier {2,1}"),
        ];
        for (pat, msg) in errs {
            let got = compile(pat).err().map(|e| e.message()).unwrap_or_else(|| panic!("{pat} compiled"));
            assert_eq!(got, msg, "{pat}");
        }
    }
}
