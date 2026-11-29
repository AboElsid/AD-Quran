use unicode_bidi::BidiInfo;

/// Returns [isolated, final, initial, medial] presentation forms for Arabic letters.
fn arabic_forms(c: char) -> Option<[char; 4]> {
    // Letters that only connect to the right (no initial/medial) use '\0' for [2],[3].
    Some(match c {
        '\u{0621}' => ['\u{FE80}', '\0', '\0', '\0'],       // ء
        '\u{0622}' => ['\u{FE81}', '\u{FE82}', '\0', '\0'], // آ
        '\u{0623}' => ['\u{FE83}', '\u{FE84}', '\0', '\0'], // أ
        '\u{0624}' => ['\u{FE85}', '\u{FE86}', '\0', '\0'], // ؤ
        '\u{0625}' => ['\u{FE87}', '\u{FE88}', '\0', '\0'], // إ
        '\u{0626}' => ['\u{FE89}', '\u{FE8A}', '\u{FE8B}', '\u{FE8C}'], // ئ
        '\u{0627}' => ['\u{FE8D}', '\u{FE8E}', '\0', '\0'], // ا
        '\u{0628}' => ['\u{FE8F}', '\u{FE90}', '\u{FE91}', '\u{FE92}'], // ب
        '\u{0629}' => ['\u{FE93}', '\u{FE94}', '\0', '\0'], // ة
        '\u{062A}' => ['\u{FE95}', '\u{FE96}', '\u{FE97}', '\u{FE98}'], // ت
        '\u{062B}' => ['\u{FE99}', '\u{FE9A}', '\u{FE9B}', '\u{FE9C}'], // ث
        '\u{062C}' => ['\u{FE9D}', '\u{FE9E}', '\u{FE9F}', '\u{FEA0}'], // ج
        '\u{062D}' => ['\u{FEA1}', '\u{FEA2}', '\u{FEA3}', '\u{FEA4}'], // ح
        '\u{062E}' => ['\u{FEA5}', '\u{FEA6}', '\u{FEA7}', '\u{FEA8}'], // خ
        '\u{062F}' => ['\u{FEA9}', '\u{FEAA}', '\0', '\0'], // د
        '\u{0630}' => ['\u{FEAB}', '\u{FEAC}', '\0', '\0'], // ذ
        '\u{0631}' => ['\u{FEAD}', '\u{FEAE}', '\0', '\0'], // ر
        '\u{0632}' => ['\u{FEAF}', '\u{FEB0}', '\0', '\0'], // ز
        '\u{0633}' => ['\u{FEB1}', '\u{FEB2}', '\u{FEB3}', '\u{FEB4}'], // س
        '\u{0634}' => ['\u{FEB5}', '\u{FEB6}', '\u{FEB7}', '\u{FEB8}'], // ش
        '\u{0635}' => ['\u{FEB9}', '\u{FEBA}', '\u{FEBB}', '\u{FEBC}'], // ص
        '\u{0636}' => ['\u{FEBD}', '\u{FEBE}', '\u{FEBF}', '\u{FEC0}'], // ض
        '\u{0637}' => ['\u{FEC1}', '\u{FEC2}', '\u{FEC3}', '\u{FEC4}'], // ط
        '\u{0638}' => ['\u{FEC5}', '\u{FEC6}', '\u{FEC7}', '\u{FEC8}'], // ظ
        '\u{0639}' => ['\u{FEC9}', '\u{FECA}', '\u{FECB}', '\u{FECC}'], // ع
        '\u{063A}' => ['\u{FECD}', '\u{FECE}', '\u{FECF}', '\u{FED0}'], // غ
        '\u{0640}' => ['\u{0640}', '\u{0640}', '\u{0640}', '\u{0640}'], // ـ (tatweel)
        '\u{0641}' => ['\u{FED1}', '\u{FED2}', '\u{FED3}', '\u{FED4}'], // ف
        '\u{0642}' => ['\u{FED5}', '\u{FED6}', '\u{FED7}', '\u{FED8}'], // ق
        '\u{0643}' => ['\u{FED9}', '\u{FEDA}', '\u{FEDB}', '\u{FEDC}'], // ك
        '\u{0644}' => ['\u{FEDD}', '\u{FEDE}', '\u{FEDF}', '\u{FEE0}'], // ل
        '\u{0645}' => ['\u{FEE1}', '\u{FEE2}', '\u{FEE3}', '\u{FEE4}'], // م
        '\u{0646}' => ['\u{FEE5}', '\u{FEE6}', '\u{FEE7}', '\u{FEE8}'], // ن
        '\u{0647}' => ['\u{FEE9}', '\u{FEEA}', '\u{FEEB}', '\u{FEEC}'], // ه
        '\u{0648}' => ['\u{FEED}', '\u{FEEE}', '\0', '\0'], // و
        '\u{0649}' => ['\u{FEEF}', '\u{FEF0}', '\0', '\0'], // ى
        '\u{064A}' => ['\u{FEF1}', '\u{FEF2}', '\u{FEF3}', '\u{FEF4}'], // ي
        _ => return None,
    })
}

pub(super) fn is_harakah(c: char) -> bool {
    matches!(c, '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06ED}')
}

fn lam_alef_ligature(alef: char, prev_connects: bool) -> Option<char> {
    Some(match (alef, prev_connects) {
        ('\u{0622}', false) => '\u{FEF5}', // ﻵ isolated
        ('\u{0622}', true)  => '\u{FEF6}', // ﻶ final
        ('\u{0623}', false) => '\u{FEF7}', // ﻷ isolated
        ('\u{0623}', true)  => '\u{FEF8}', // ﻸ final
        ('\u{0625}', false) => '\u{FEF9}', // ﻹ isolated
        ('\u{0625}', true)  => '\u{FEFA}', // ﻺ final
        ('\u{0627}', false) => '\u{FEFB}', // ﻻ isolated
        ('\u{0627}', true)  => '\u{FEFC}', // ﻼ final
        _ => return None,
    })
}

/// Exact, zero-bug Arabic contextual reshaper with proper Lam-Alef (U+FEF5..U+FEFC) ligatures.
fn reshape_arabic(input: &str) -> String {
    let chars: Vec<char> = input.chars().filter(|&c| !is_harakah(c)).collect();
    let mut out = String::with_capacity(input.len() * 2);
    let mut i = 0;
    let mut prev_connects = false;

    while i < chars.len() {
        let c = chars[i];
        // Handle Lam + Alef/Hamza/Madda ligatures as a single Presentation Form-B glyph
        if c == '\u{0644}' && i + 1 < chars.len() {
            if let Some(lig) = lam_alef_ligature(chars[i + 1], prev_connects) {
                out.push(lig);
                prev_connects = false; // Lam-Alef never connects to the following letter
                i += 2;
                continue;
            }
        }
        if let Some(forms) = arabic_forms(c) {
            let can_connect_after = forms[2] != '\0';
            let next_connects = if can_connect_after && i + 1 < chars.len() {
                arabic_forms(chars[i + 1]).map(|nf| nf[1] != '\0').unwrap_or(false)
            } else {
                false
            };
            let shaped = match (prev_connects && forms[1] != '\0', next_connects && forms[2] != '\0') {
                (true, true) => forms[3],
                (true, false) => forms[1],
                (false, true) => forms[2],
                (false, false) => forms[0],
            };
            out.push(shaped);
            prev_connects = can_connect_after;
        } else {
            out.push(c);
            prev_connects = false;
        }
        i += 1;
    }
    out
}

/// Shapes and reorders Arabic text for proper RTL rendering in egui.
pub fn ar(input: &str) -> String {
    if !input.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        return input.to_string();
    }
    let reshaped = reshape_arabic(input);
    let bidi = BidiInfo::new(&reshaped, Some(unicode_bidi::Level::rtl()));
    let mut out = String::with_capacity(reshaped.len());
    for (i, para) in bidi.paragraphs.iter().enumerate() {
        if i > 0 { out.push('\n'); }
        let line = para.range.clone();
        let (levels, runs) = bidi.visual_runs(para, line);
        for run in runs {
            if run.is_empty() {
                continue;
            }
            if levels[run.start].is_rtl() {
                for ch in reshaped[run].chars().rev() {
                    out.push(match ch {
                        '(' => ')',
                        ')' => '(',
                        '[' => ']',
                        ']' => '[',
                        '{' => '}',
                        '}' => '{',
                        '«' => '»',
                        '»' => '«',
                        '<' => '>',
                        '>' => '<',
                        _ => ch,
                    });
                }
            } else {
                out.push_str(&reshaped[run]);
            }
        }
    }
    out
}

/// Formats Arabic countable nouns properly (0, 1, 2, 3..10, 11+).
pub fn ar_count(n: usize, one: &str, two: &str, plural: &str, singular_acc: &str) -> String {
    match n {
        0 => format!("لا توجد {}", plural),
        1 => one.to_string(),
        2 => two.to_string(),
        _ => {
            let rem = n % 100;
            if (3..=10).contains(&rem) {
                format!("{} {}", n, plural)
            } else {
                format!("{} {}", n, singular_acc)
            }
        }
    }
}
