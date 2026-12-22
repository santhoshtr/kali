//! OpenType features, generated from what each glyph renders.
//!
//! A glyph's text comes from its Ductus header (`: U+0D15`, `: "ക്ക"`), or
//! from its codepoint for the fallback glyphs that only the UFO has. A rule
//! finds its input glyphs by text: "ക്ക" needs the glyphs whose texts are
//! "ക", "്" and "ക". Mark positioning is not written here: fontc makes
//! `abvm`/`blwm` from the anchors.

use ductus_core::doc::Document;
use ductus_core::names::chillu_sequence;
use norad::Font;
use std::collections::HashMap;
use std::fmt::Write;

const VIRAMA: char = '\u{0D4D}';
/// ്ര: the pre-base form of ra.
const REPH: &str = "\u{0D4D}\u{0D30}";
/// ്യ and ്വ: the post-base forms of ya and va.
const POST_BASE_FORMS: [&str; 2] = ["\u{0D4D}\u{0D2F}", "\u{0D4D}\u{0D35}"];
/// ു ൂ ൃ ൄ ൢ ൣ: vowel signs that join the consonant they follow.
const CONJOINING_VOWEL_SIGNS: [char; 6] = [
    '\u{0D41}', '\u{0D42}', '\u{0D43}', '\u{0D44}', '\u{0D62}', '\u{0D63}',
];

struct GlyphInfo {
    name: String,
    text: Option<String>,
    /// For `base.suffix` names: the suffix.
    variant: Option<String>,
    anchors: Vec<String>,
}

impl GlyphInfo {
    /// A glyph that attaches to another glyph through a `_name` anchor.
    fn is_mark(&self) -> bool {
        self.anchors.iter().any(|a| a.starts_with('_'))
    }
}

pub struct Features {
    /// The feature file.
    pub fea: String,
    /// GDEF category of each glyph: "base" or "mark".
    pub categories: Vec<(String, &'static str)>,
    /// Rules whose output glyph exists but some input glyph does not.
    pub notes: Vec<String>,
}

pub fn generate(doc: &Document, font: &Font) -> Features {
    let glyphs = inventory(doc, font);
    let mut rules = Rules::new(&glyphs);

    let chillus = rules.chillus();
    let conjuncts = rules.conjuncts();
    let below_base_forms = rules.spelled_out(is_below_base_form);
    let post_base_forms = rules.spelled_out(|text| POST_BASE_FORMS.contains(&text));
    let reph = rules.spelled_out(|text| text == REPH);
    let reph_conjuncts = rules.reph_conjuncts();
    let vowel_ligatures = rules.vowel_ligatures();
    let mark_variants = rules.mark_variants();

    let mut fea = String::new();
    fea.push_str("languagesystem DFLT dflt;\nlanguagesystem mlm2 dflt;\n");
    write_feature(
        &mut fea,
        "akhn",
        &[("chillus", &chillus), ("conjuncts", &conjuncts)],
    );
    write_feature(&mut fea, "pref", &[("reph", &reph)]);
    write_feature(&mut fea, "blwf", &[("below_base_forms", &below_base_forms)]);
    write_feature(&mut fea, "pstf", &[("post_base_forms", &post_base_forms)]);
    write_feature(&mut fea, "pres", &[("reph_conjuncts", &reph_conjuncts)]);
    write_feature(
        &mut fea,
        "psts",
        &[
            ("vowel_ligatures", &vowel_ligatures),
            ("mark_variants", &mark_variants),
        ],
    );

    let categories = glyphs
        .iter()
        .filter(|g| g.name != ".notdef")
        .map(|g| (g.name.clone(), if g.is_mark() { "mark" } else { "base" }))
        .collect();

    Features {
        fea,
        categories,
        notes: rules.notes,
    }
}

/// The glyphs of the font, in Ductus source order, then the fallback glyphs.
fn inventory(doc: &Document, font: &Font) -> Vec<GlyphInfo> {
    let anchors = |name: &str| -> Vec<String> {
        font.default_layer()
            .get_glyph(name)
            .map(|g| {
                g.anchors
                    .iter()
                    .filter_map(|a| a.name.as_ref().map(|n| n.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    };

    let mut glyphs: Vec<GlyphInfo> = doc
        .glyphs
        .iter()
        .map(|g| GlyphInfo {
            name: g.name.clone(),
            text: g.text.clone(),
            variant: g.variant.clone(),
            anchors: anchors(&g.name),
        })
        .collect();

    for glyph in font.default_layer().iter() {
        if doc.glyphs.iter().any(|g| g.name == glyph.name().as_str()) {
            continue;
        }
        glyphs.push(GlyphInfo {
            name: glyph.name().to_string(),
            text: glyph.codepoints.iter().next().map(String::from),
            variant: None,
            anchors: anchors(glyph.name()),
        });
    }
    glyphs
}

struct Rules<'a> {
    glyphs: &'a [GlyphInfo],
    /// Text → glyph name, for glyphs that are not variants.
    by_text: HashMap<&'a str, &'a str>,
    notes: Vec<String>,
}

impl<'a> Rules<'a> {
    fn new(glyphs: &'a [GlyphInfo]) -> Self {
        let by_text = glyphs
            .iter()
            .filter(|g| g.variant.is_none())
            .filter_map(|g| Some((g.text.as_deref()?, g.name.as_str())))
            .collect();
        Self {
            glyphs,
            by_text,
            notes: Vec::new(),
        }
    }

    /// Glyphs that are not variants, with their text.
    fn texts(&self) -> impl Iterator<Item = (&'a GlyphInfo, &'a str)> + use<'a> {
        self.glyphs
            .iter()
            .filter(|g| g.variant.is_none())
            .filter_map(|g| Some((g, g.text.as_deref()?)))
    }

    /// `sub <inputs> by <output>;`, or `None` with a note when an input
    /// glyph is missing.
    fn ligature(&mut self, inputs: &[&str], output: &str) -> Option<String> {
        let mut names = Vec::with_capacity(inputs.len());
        for input in inputs {
            match self.by_text.get(input) {
                Some(name) => names.push(*name),
                None => {
                    self.notes.push(format!(
                        "no rule for {output}: no glyph renders \"{input}\""
                    ));
                    return None;
                }
            }
        }
        Some(format!("sub {} by {output};", names.join(" ")))
    }

    /// A ligature for each glyph whose text matches, from its characters.
    fn spelled_out(&mut self, matches: impl Fn(&str) -> bool) -> Vec<String> {
        let selected: Vec<_> = self.texts().filter(|(_, text)| matches(text)).collect();
        selected
            .into_iter()
            .filter_map(|(glyph, text)| {
                let chars: Vec<String> = text.chars().map(String::from).collect();
                let inputs: Vec<&str> = chars.iter().map(String::as_str).collect();
                self.ligature(&inputs, &glyph.name)
            })
            .collect()
    }

    /// Consonant + virama + ZWJ → atomic chillu.
    fn chillus(&mut self) -> Vec<String> {
        let selected: Vec<_> = self
            .texts()
            .filter_map(|(glyph, text)| {
                let mut chars = text.chars();
                let chillu = chars.next().filter(|_| chars.next().is_none())?;
                Some((glyph, chillu_sequence(chillu)?))
            })
            .collect();
        selected
            .into_iter()
            .filter_map(|(glyph, sequence)| {
                let chars: Vec<String> = sequence.chars().map(String::from).collect();
                let inputs: Vec<&str> = chars.iter().map(String::as_str).collect();
                self.ligature(&inputs, &glyph.name)
            })
            .collect()
    }

    /// Consonants joined by virama: ക്ക, സ്റ്റ. A conjunct that ends in ്ര
    /// is made in `pres` instead.
    fn conjuncts(&mut self) -> Vec<String> {
        self.spelled_out(|text| is_conjunct(text) && !text.ends_with(REPH))
    }

    /// ്ര + base → reph conjunct: ത്ര is ്ര + ത, after HarfBuzz has moved
    /// ്ര in front of its base.
    fn reph_conjuncts(&mut self) -> Vec<String> {
        let selected: Vec<_> = self
            .texts()
            .filter(|(_, text)| is_conjunct(text) && text.ends_with(REPH))
            .collect();
        selected
            .into_iter()
            .filter_map(|(glyph, text)| {
                let base = &text[..text.len() - REPH.len()];
                self.ligature(&[REPH, base], &glyph.name)
            })
            .collect()
    }

    /// Base + conjoining vowel sign → a drawn ligature: നു.
    fn vowel_ligatures(&mut self) -> Vec<String> {
        let selected: Vec<_> = self
            .texts()
            .filter_map(|(glyph, text)| {
                let sign = text.chars().last()?;
                let base = &text[..text.len() - sign.len_utf8()];
                (!base.is_empty() && CONJOINING_VOWEL_SIGNS.contains(&sign))
                    .then(|| (glyph, base, sign.to_string()))
            })
            .collect();
        selected
            .into_iter()
            .filter_map(|(glyph, base, sign)| self.ligature(&[base, &sign], &glyph.name))
            .collect()
    }

    /// A variant of a sign that attaches as a mark replaces the sign after
    /// each glyph that has the matching anchor: `ml_sign_u.loop` with
    /// `_bottom_u` replaces `ml_sign_u` after the glyphs with `bottom_u`.
    /// These can be marks too: the loop attaches below ്ല (mark to mark).
    fn mark_variants(&mut self) -> Vec<String> {
        let mut rules = Vec::new();
        for variant in self.glyphs.iter().filter(|g| g.variant.is_some()) {
            let Some(sign) = variant.text.as_deref() else {
                continue;
            };
            let Some(sign_glyph) = self.by_text.get(sign) else {
                continue;
            };
            for anchor in variant.anchors.iter().filter_map(|a| a.strip_prefix('_')) {
                let bases: Vec<&str> = self
                    .glyphs
                    .iter()
                    .filter(|g| g.anchors.iter().any(|a| a == anchor))
                    .map(|g| g.name.as_str())
                    .collect();
                if !bases.is_empty() {
                    rules.push(format!(
                        "sub [{}] {sign_glyph}' by {};",
                        bases.join(" "),
                        variant.name
                    ));
                }
            }
        }
        rules
    }
}

/// Virama + consonant, other than the pre-base and post-base forms: ്ല.
/// In `blwf`, the form also tells HarfBuzz that the consonant is below the
/// base, so the consonant before the virama becomes the base.
fn is_below_base_form(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next() == Some(VIRAMA)
        && chars.next().is_some_and(is_consonant)
        && chars.next().is_none()
        && text != REPH
        && !POST_BASE_FORMS.contains(&text)
}

/// Two or more consonants joined by virama, and nothing else.
fn is_conjunct(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.len() >= 3
        && chars.len() % 2 == 1
        && chars.iter().enumerate().all(|(i, &c)| {
            if i % 2 == 0 {
                is_consonant(c)
            } else {
                c == VIRAMA
            }
        })
}

fn is_consonant(c: char) -> bool {
    ('\u{0D15}'..='\u{0D3A}').contains(&c)
}

/// A feature with its lookups. Empty lookups are left out, and so is a
/// feature without lookups.
fn write_feature(fea: &mut String, tag: &str, lookups: &[(&str, &[String])]) {
    let lookups: Vec<_> = lookups
        .iter()
        .filter(|(_, rules)| !rules.is_empty())
        .collect();
    if lookups.is_empty() {
        return;
    }
    for (name, rules) in &lookups {
        writeln!(fea, "\nlookup {name} {{").unwrap();
        for rule in rules.iter() {
            writeln!(fea, "    {rule}").unwrap();
        }
        writeln!(fea, "}} {name};").unwrap();
    }
    writeln!(fea, "\nfeature {tag} {{\n    script mlm2;").unwrap();
    for (name, _) in &lookups {
        writeln!(fea, "    lookup {name};").unwrap();
    }
    writeln!(fea, "}} {tag};").unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conjuncts_are_consonants_joined_by_virama() {
        assert!(is_conjunct("ക്ക"));
        assert!(is_conjunct("സ്റ്റ"));
        assert!(is_conjunct("ത്ര"));
        assert!(!is_conjunct("ക"));
        assert!(!is_conjunct("്ര"));
        assert!(!is_conjunct("ന്‍"));
        assert!(!is_conjunct("നു"));
        assert!(!is_conjunct("ക്ക്"));
    }

    #[test]
    fn below_base_forms_exclude_reph_and_post_base_forms() {
        assert!(is_below_base_form("്ല"));
        assert!(!is_below_base_form("്ര"));
        assert!(!is_below_base_form("്യ"));
        assert!(!is_below_base_form("്വ"));
        assert!(!is_below_base_form("ല്ല"));
        assert!(!is_below_base_form("്"));
    }
}
