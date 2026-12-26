//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" / "明天下午3点看牙" → a title, a day and maybe a time.
use crate::date::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "wtorek", "wt"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "czwartek", "czw"],
    &["friday", "fri", "piątek", "piatek", "pt"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd"],
];

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

fn next_weekday(today: Date, wd: usize) -> Date {
    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
    today.add(if ahead == 0 { 7 } else { ahead })
}

fn chinese_day(s: &str, today: Date) -> Option<(Date, &str)> {
    for (n, day) in ["今天", "明天", "后天"].iter().enumerate() {
        if let Some(rest) = s.strip_prefix(day) {
            return Some((today.add(n as i64), rest));
        }
    }
    let mut chars = s.strip_prefix("星期").or_else(|| s.strip_prefix('周'))?.chars();
    let day = chars.next()?;
    let wd = "一二三四五六日天".chars().position(|c| c == day)?;
    Some((next_weekday(today, wd.min(6)), chars.as_str()))
}

/// Chinese time and title often share a single token, e.g. "下午3点半开会".
fn chinese_time(s: &str) -> Option<(i64, &str)> {
    let (body, pm) = if let Some(rest) = s.strip_prefix("上午").or_else(|| s.strip_prefix("早上")) {
        (rest, Some(false))
    } else if let Some(rest) = s.strip_prefix("下午").or_else(|| s.strip_prefix("晚上")) {
        (rest, Some(true))
    } else {
        (s, None)
    };
    let (h, rest) = body.split_at(body.find(|c: char| !c.is_ascii_digit())?);
    if h.len() > 2 {
        return None;
    }
    let hour = h.parse::<i64>().ok()?;
    let hour = match pm {
        Some(p) if (1..=12).contains(&hour) => hour % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None if hour < 24 => hour,
        None => return None,
    };
    let (min, title) = if let Some(rest) = rest.strip_prefix('点') {
        if let Some(title) = rest.strip_prefix('半') {
            (30, title)
        } else {
            let title = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            if title == rest {
                (0, title)
            } else {
                let digits = rest.strip_suffix(title)?;
                if digits.len() > 2 {
                    return None;
                }
                (digits.parse::<i64>().ok()?, title.strip_prefix('分').unwrap_or(title))
            }
        }
    } else {
        let rest = rest.strip_prefix([':', '：'])?;
        let (m, title) = rest.split_at_checked(2)?;
        if !m.bytes().all(|c| c.is_ascii_digit()) || title.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        (m.parse().ok()?, title)
    };
    (min < 60).then_some((hour * 60 + min, title))
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        i += 1;
        if !raw.is_ascii() {
            let named_day = (day == today).then(|| chinese_day(raw, today)).flatten();
            let (date, rest) = named_day.unwrap_or((day, raw));
            if rest.is_empty() {
                day = date;
                continue;
            }
            if minutes.is_none() {
                if let Some((m, title)) = chinese_time(rest) {
                    day = date;
                    minutes = Some(m);
                    if !title.is_empty() {
                        words.push(title);
                    }
                    continue;
                }
            }
        }
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            let hit = match low.as_str() {
                "today" | "dzisiaj" | "dziś" | "dzis" => Some(today),
                "tomorrow" | "jutro" => Some(today.add(1)),
                "pojutrze" => Some(today.add(2)),
                _ => DAYS.iter().position(|n| n.contains(&low.as_str())).map(|wd| next_weekday(today, wd)),
            };
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "o", "w", "we", "na", "@"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// Timer commands in Start. Chinese input does not require a space before the number.
pub fn timer_command(query: &str) -> Option<i64> {
    for prefix in ["倒计时", "计时器", "计时"] {
        if let Some(rest) = query.strip_prefix(prefix) {
            return duration(rest);
        }
    }
    let (cmd, rest) = query.split_once(char::is_whitespace)?;
    if cmd.eq_ignore_ascii_case("timer") || cmd.eq_ignore_ascii_case("minutnik") {
        duration(rest)
    } else {
        None
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30`, `1小时30分钟` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once([':', '：']) {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "godz" | "g" | "小时" | "时" => 3600,
            "m" | "min" | "mins" | "minutes" | "minut" | "分钟" | "分" => 60,
            "s" | "sec" | "secs" | "sek" | "秒" | "秒钟" => 1,
            _ => return None,
        };
        let secs = (num.replace(',', ".").parse::<f64>().ok()? * k as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if matches!(c, '.' | ',') && !num.is_empty() && unit.is_empty() {
            // "1.5h", or "2,5 min" the way it is written in Polish.
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn chinese_entries() {
        let t = Date::new(2026, 12, 24);
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("明天下午3点看牙"), Some(("看牙".into(), t.add(1), Some(900))));
        assert_eq!(p("周五上午9点半 开会"), Some(("开会".into(), t.add(1), Some(570))));
        assert_eq!(p("后天 15：30 取快递"), Some(("取快递".into(), t.add(2), Some(930))));
        assert_eq!(p("星期天 休息"), Some(("休息".into(), t.add(3), None)));
        assert_eq!(p("今天13:00午餐"), Some(("午餐".into(), t, Some(780))));
        assert_eq!(p("明天的安排"), Some(("明天的安排".into(), t, None)));
        assert_eq!(p("25点开会"), Some(("25点开会".into(), t, None)));
        assert_eq!(p("周二 8点65分开会"), Some(("8点65分开会".into(), t.add(5), None)));
        assert_eq!(p("明天9点"), None);
    }
    #[test]
    fn timer_commands() {
        for (q, secs) in [("计时 10 分钟", 600), ("计时器1小时30分", 5400), ("倒计时90秒", 90), ("计时10", 600), ("Timer 1m30s", 90), ("minutnik 10", 600)] {
            assert_eq!(timer_command(q), Some(secs), "{q}");
        }
        for q in ["计时器", "计时 0", "倒计时25小时", "10分钟", "timer10"] {
            assert_eq!(timer_command(q), None, "{q}");
        }
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 0),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("1.5h", 5400),
            ("2,5 min", 150),
            ("0.5 h 10m", 2400),
            ("1..5h", 0),
            ("1.5", 0),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
