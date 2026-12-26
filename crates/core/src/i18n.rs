//! English is the source language; the key is the English text itself.
use crate::config::Lang;
use crate::date::Date;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

// The UI and background jobs use the same language. Lang::ALL is in discriminant order.
static LANGUAGE: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn set_language(lang: Lang) {
    LANGUAGE.store(lang as u8, Ordering::Relaxed);
}
pub fn language() -> Lang {
    Lang::ALL[LANGUAGE.load(Ordering::Relaxed) as usize]
}
pub fn polish() -> bool {
    language() == Lang::Pl
}
pub fn chinese() -> bool {
    language() == Lang::Zh
}

type Table = HashMap<&'static str, &'static str>;
const PL: &str = include_str!("pl.txt");
const ZH: &str = include_str!("zh.txt");
fn table(lang: Lang) -> Option<&'static Table> {
    static POLISH: OnceLock<Table> = OnceLock::new();
    static CHINESE: OnceLock<Table> = OnceLock::new();
    let (cache, text) = match lang {
        Lang::Pl => (&POLISH, PL),
        Lang::Zh => (&CHINESE, ZH),
        Lang::En | Lang::Auto => return None,
    };
    Some(cache.get_or_init(|| text.lines().filter_map(|l| l.split_once(" = ")).collect()))
}

pub fn tr(en: &'static str) -> &'static str {
    table(language()).and_then(|t| t.get(en)).copied().unwrap_or(en)
}
pub fn known(en: &str) -> bool {
    [Lang::Pl, Lang::Zh].iter().all(|&l| table(l).is_some_and(|t| t.contains_key(en)))
}

/// Chinese uses a classifier instead of a plural and may put the count last.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], zh: &str) -> String {
    if chinese() {
        return zh.replace("{}", &n.to_string());
    }
    let word = if polish() {
        match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        }
    } else if n == 1 {
        one
    } else {
        many
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const MONTHS_ZH: [&str; 12] = ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"];
const DAYS_ZH: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const SHORT_ZH: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

pub fn weekday(w: usize) -> &'static str {
    match language() {
        Lang::Pl => DAYS_PL[w % 7],
        Lang::Zh => DAYS_ZH[w % 7],
        _ => DAYS[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match language() {
        Lang::Pl => SHORT_PL[w % 7],
        Lang::Zh => SHORT_ZH[w % 7],
        _ => &DAYS[w % 7][..3],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match language() {
        Lang::Pl => MONTHS_PL_NOM[i],
        Lang::Zh => MONTHS_ZH[i],
        _ => MONTHS[i],
    }
}
pub fn month_title(d: Date) -> String {
    if chinese() {
        format!("{}年{}", d.y, month(d.m))
    } else {
        format!("{} {}", month(d.m), d.y)
    }
}
pub fn short_date(d: Date) -> String {
    let w = weekday_short(d.weekday());
    if chinese() {
        format!("{}日 {w}", d.d)
    } else {
        format!("{w} {}", d.d)
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `12月24日 星期四`.
pub fn long_date(d: Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    let w = weekday(d.weekday());
    match language() {
        Lang::Pl => format!("{w}, {} {}", d.d, MONTHS_PL[i]),
        Lang::Zh => format!("{}{}日 {w}", MONTHS_ZH[i], d.d),
        _ => format!("{w}, {} {}", MONTHS[i], d.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matching_keys_and_placeholders() {
        for (lang, text) in [(Lang::Pl, PL), (Lang::Zh, ZH)] {
            let t = table(lang).unwrap();
            assert_eq!(t.len(), text.lines().count(), "duplicate or malformed entry in {lang:?}");
            for (key, value) in t {
                assert!(known(key) && !value.trim().is_empty(), "{lang:?}: {key}");
                assert_eq!(key.matches("{}").count(), value.matches("{}").count(), "{lang:?}: {key}");
            }
        }
    }
}
