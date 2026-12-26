//! Run the language switch in its own process so other tests always start in English.
use smooth_core::config::Lang;
use smooth_core::date::{clock, exact, span, Date};
use smooth_core::i18n::*;

#[test]
fn switch_languages() {
    let d = Date::new(2026, 12, 24);
    let f = |n| plural(n, "file", "files", ["plik", "pliki", "plików"], "{} 个文件");
    assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
    set_language(Lang::Pl);
    assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
    assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
    assert_eq!(long_date(d), "czwartek, 24 grudnia");
    assert_eq!(month_title(d), "Grudzień 2026");
    assert_eq!(tr("Language"), "Język");
    set_language(Lang::Zh);
    assert_eq!(tr("Language"), "语言");
    assert_eq!(tr("Uninstall {}?").replace("{}", "Smooth"), "要卸载 Smooth 吗？");
    assert_eq!(tr("untranslated text"), "untranslated text");
    assert_eq!(f(1), "1 个文件");
    assert_eq!(f(12), "12 个文件");
    assert_eq!(month_title(d), "2026年12月");
    assert_eq!(long_date(d), "12月24日 星期四");
    assert_eq!(short_date(d), "24日 周四");
    assert_eq!(weekday_short(6), "周日");
    assert_eq!(clock(0, false), "上午12:00");
    assert_eq!(clock(785, false), "下午1:05");
    assert_eq!(clock(785, true), "13:05");
    assert_eq!(span(4 * 3600 + 13 * 60), "4小时13分");
    assert_eq!(span(7200), "2小时");
    assert_eq!(span(4 * 86400), "4天");
    assert_eq!(exact(90), "1分30秒");
    assert_eq!(exact(600), "10分钟");
    set_language(Lang::En);
    assert_eq!(tr("Language"), "Language");
    assert_eq!(long_date(d), "Thursday, December 24");
    assert_eq!(short_date(d), "Thu 24");
    assert_eq!(exact(600), "10m");
}
