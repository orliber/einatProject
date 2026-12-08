//! The ADOS-2 observations as simple choices (D-222). In her reports the same sentence serves
//! a child who meets the criteria and one who does not, and only its ending changes. So each
//! thing she looks at is an item with two or three fixed endings: she picks, the sentences
//! are put in the section in code (no AI), and she adds the example from the room.
//!
//! The sentences are general wording that fits any child. They hold no name: the subject is
//! "הוא" or "היא", by the case's grammatical gender.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::GrammaticalGender;

/// The three parts of the ADOS description, as the communication section names them (D-214).
pub const ADOS_AREAS: [(&str, &str); 3] = [
    ("language", "שפה ותקשורת"),
    ("social", "אינטראקציה חברתית הדדית"),
    ("play", "משחק והתנהגויות סטריאוטיפיות"),
];

/// The marker for the example she adds from the room; the finish screen lists it until she
/// writes it.
pub const EXAMPLE_MARK: &str = "כך לדוגמא, [חסר: דוגמה מהחדר].";

struct Opt {
    key: &'static str,
    label: &'static str,
    male: &'static str,
    /// Empty: the sentence has no gendered word, and `male` serves both.
    female: &'static str,
}

struct Item {
    key: &'static str,
    area: &'static str,
    title: &'static str,
    options: &'static [Opt],
}

const fn same(key: &'static str, label: &'static str, text: &'static str) -> Opt {
    Opt {
        key,
        label,
        male: text,
        female: "",
    }
}

const ITEMS: &[Item] = &[
    Item {
        key: "directed_speech",
        area: "language",
        title: "דיבור מכוון לזולת",
        options: &[
            Opt {
                key: "typical",
                label: "מכוון ומעגלי",
                male: "דיבורו מכוון לזולת לשם הבעת רצונו.",
                female: "דיבורה מכוון לזולת לשם הבעת רצונה.",
            },
            Opt {
                key: "inconsistent",
                label: "לא עקבי ולא מעגלי",
                male: "דיבורו מכוון לזולת לשם הבעת רצונו, אך לא באופן עקבי ולא באופן מעגלי המשמר מעגלי תקשורת.",
                female: "דיבורה מכוון לזולת לשם הבעת רצונה, אך לא באופן עקבי ולא באופן מעגלי המשמר מעגלי תקשורת.",
            },
        ],
    },
    Item {
        key: "conversation",
        area: "language",
        title: "הרחבת שיח",
        options: &[
            Opt {
                key: "typical",
                label: "שיחה מעגלית",
                male: "ישנה שיחה מעגלית, בה הוא יוזם שיחה ומשאיר פתיחים להמשך השיחה.",
                female: "ישנה שיחה מעגלית, בה היא יוזמת שיחה ומשאירה פתיחים להמשך השיחה.",
            },
            Opt {
                key: "own_topics",
                label: "מרחיב רק בנושאים מעולמו",
                male: "בתכנים מתוך עולמו הוא מרחיב את מעגלי התקשורת. לעומת זאת, הוא מתקשה להרחיב מעגלי שיח מתחומי העניין של האחר, אז תשובותיו נוטות להיות קצרות או לחילופין ללא מענה, והשיח מצומצם לכדי מעגל אחד.",
                female: "בתכנים מתוך עולמה היא מרחיבה את מעגלי התקשורת. לעומת זאת, היא מתקשה להרחיב מעגלי שיח מתחומי העניין של האחר, אז תשובותיה נוטות להיות קצרות או לחילופין ללא מענה, והשיח מצומצם לכדי מעגל אחד.",
            },
            Opt {
                key: "difficulty",
                label: "מגיב ואינו מרחיב",
                male: "הוא מגיב לפנייה שפתית כלפיו, אך אינו מרחיב, שואל או מתעניין.",
                female: "היא מגיבה לפנייה שפתית כלפיה, אך איננה מרחיבה, שואלת או מתעניינת.",
            },
        ],
    },
    Item {
        key: "echolalia",
        area: "language",
        title: "אקולליה ודיבור חזרתי",
        options: &[
            same("typical", "לא נשמעה", "לא נשמעה אקולליה מיידית או מושהית."),
            same(
                "difficulty",
                "נשמעה",
                "נשמעו משפטים חזרתיים, כולל אקולליה מושהית.",
            ),
        ],
    },
    Item {
        key: "eye_contact",
        area: "social",
        title: "קשר עין",
        options: &[
            same(
                "typical",
                "מתוכלל",
                "קיים קשר עין, מתוכלל עם ערוצי תקשורת נוספים.",
            ),
            same(
                "inconsistent",
                "לא מתוכלל באופן עקבי",
                "קיים קשר עין, אולם לא מתוכלל באופן עקבי עם ערוצי תקשורת נוספים כגון הפקה קולית או ג'סטות לביטוי כוונה.",
            ),
            Opt {
                key: "responses",
                label: "מותאם ביוזמה, לא עקבי בתגובה",
                male: "קשר העין שלו אינו עקבי בתגובות לאחר; ביוזמות הוא לרוב מותאם ומופנה לאחר.",
                female: "קשר העין שלה אינו עקבי בתגובות לאחר; ביוזמות הוא לרוב מותאם ומופנה לאחר.",
            },
            same(
                "attention",
                "לא עקבי, על רקע קשבי",
                "קשר העין לא עקבי ומותנה בהיסח דעת קשבי.",
            ),
        ],
    },
    Item {
        key: "channels",
        area: "social",
        title: "תכלול ערוצי תקשורת",
        options: &[
            same(
                "typical",
                "מתוכללים",
                "אופנויות התקשורת לרוב מתוכללות ומסונכרנות, כולל הפקה קולית וג'סטות לביטוי כוונה.",
            ),
            same(
                "difficulty",
                "קושי בתכלול",
                "קיים קושי בתכלול ערוצי תקשורת של קשר עין, הפקה קולית וג'סטות לביטוי כוונה.",
            ),
        ],
    },
    Item {
        key: "expressions",
        area: "social",
        title: "הבעות פנים",
        options: &[
            same(
                "typical",
                "מגוונות ומופנות לאחר",
                "קיים מנעד רגשי והבעות פנים הכוללות הפתעה, חקירה, הבעת עניין ותסכול, המופנות לאחר.",
            ),
            Opt {
                key: "not_directed",
                label: "מגוונות, לרוב לא מופנות",
                male: "הבעות פניו מגוונות, אך לרוב אינן מופנות כלפי האחר.",
                female: "הבעות פניה מגוונות, אך לרוב אינן מופנות כלפי האחר.",
            },
            same("limited", "מצומצמות", "מגוון הבעות הפנים מצומצם."),
        ],
    },
    Item {
        key: "gaze_following",
        area: "social",
        title: "מעקב אחר הצבעה ומבט",
        options: &[
            Opt {
                key: "typical",
                label: "נעזר במבט כרמז חברתי",
                male: "הוא עוקב במבטו אחר הצבעה של הזולת ונעזר במבט כרמז חברתי.",
                female: "היא עוקבת במבטה אחר הצבעה של הזולת ונעזרת במבט כרמז חברתי.",
            },
            Opt {
                key: "inconsistent",
                label: "עוקב, לא נעזר באופן עקבי",
                male: "הוא עוקב במבטו אחר הצבעה של הזולת, אך אינו נעזר במבט כרמז חברתי באופן עקבי.",
                female: "היא עוקבת במבטה אחר הצבעה של הזולת, אך איננה נעזרת במבט כרמז חברתי באופן עקבי.",
            },
        ],
    },
    Item {
        key: "reciprocity",
        area: "social",
        title: "הדדיות",
        options: &[
            same(
                "typical",
                "רצף והדדיות",
                "ישנו רצף באינטראקציה החברתית והדדיות רגשית, ללא קושי בקיום מעגלי שיח שוטפים.",
            ),
            same(
                "difficulty",
                "מצומצמת בתדירות ובהקשרים",
                "קיימת תקשורת חברתית הדדית, אך היא מצומצמת בתדירות ובהקשרים.",
            ),
        ],
    },
    Item {
        key: "enjoyment",
        area: "social",
        title: "מקור ההנאה",
        options: &[
            same(
                "typical",
                "מהחוויה המשותפת",
                "נצפו חיוך והנאה מהחוויה המשותפת עם האחר.",
            ),
            same(
                "difficulty",
                "מהמשחק יותר מהשיתוף",
                "נצפו חיוך והנאה המופקים על פי רוב מהמשחק, ופחות מהחוויה המשותפת עם האחר.",
            ),
        ],
    },
    Item {
        key: "overtures",
        area: "social",
        title: "פניות לאחר",
        options: &[
            Opt {
                key: "typical",
                label: "לעזרה וגם לשיתוף",
                male: "פניותיו לאחר מותאמות, לשם בקשת עזרה וגם לשם שיתוף.",
                female: "פניותיה לאחר מותאמות, לשם בקשת עזרה וגם לשם שיתוף.",
            },
            Opt {
                key: "limited",
                label: "מוגבלות",
                male: "פניותיו מוגבלות בתדירות, באיכות ובהקשר.",
                female: "פניותיה מוגבלות בתדירות, באיכות ובהקשר.",
            },
            Opt {
                key: "needs_only",
                label: "בעיקר לצרכים",
                male: "ישנן מעט פניות לקבלת תשומת לב של האחר שאינן קשורות בצרכיו.",
                female: "ישנן מעט פניות לקבלת תשומת לב של האחר שאינן קשורות בצרכיה.",
            },
        ],
    },
    Item {
        key: "interests",
        area: "play",
        title: "תחומי עניין",
        options: &[
            same(
                "typical",
                "לא עלו תחומים מוגבלים",
                "לא עלו תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג.",
            ),
            same(
                "difficulty",
                "תחום עניין מוגבל",
                "עלו תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג: [חסר: התחום].",
            ),
        ],
    },
    Item {
        key: "motor_sensory",
        area: "play",
        title: "תנועות וחושים",
        options: &[
            same(
                "typical",
                "לא נצפו",
                "לא נצפו תנועות מוטוריות סטריאוטיפיות או חיפוש חושי חריג.",
            ),
            same(
                "difficulty",
                "התעניינות חושית חריגה",
                "נצפתה התעניינות סנסורית יוצאת דופן, שהתבטאה כך: [חסר: במה התבטאה].",
            ),
        ],
    },
];

/// One ending of an item, worded for the case's child.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AdosOption {
    pub key: String,
    /// The short name of the choice.
    pub label: String,
    /// The sentence that goes into the section.
    pub text: String,
}

/// One thing she looks at in the ADOS, with its endings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AdosItem {
    pub key: String,
    /// The key of its part ([`ADOS_AREAS`]).
    pub area: String,
    /// The heading of its part, as the section prints it.
    pub area_title: String,
    pub title: String,
    pub options: Vec<AdosOption>,
}

/// One choice of hers: an item and the ending she picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AdosChoice {
    pub item: String,
    pub option: String,
}

fn worded(o: &Opt, gender: Option<GrammaticalGender>) -> &'static str {
    if gender == Some(GrammaticalGender::Female) && !o.female.is_empty() {
        o.female
    } else {
        o.male
    }
}

fn area_title(key: &str) -> &'static str {
    ADOS_AREAS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, t)| t)
}

/// Every item with its endings, worded by `gender` (masculine while none is set, as in the
/// forms she writes from).
#[must_use]
pub fn ados_items(gender: Option<GrammaticalGender>) -> Vec<AdosItem> {
    ITEMS
        .iter()
        .map(|i| AdosItem {
            key: i.key.to_owned(),
            area: i.area.to_owned(),
            area_title: area_title(i.area).to_owned(),
            title: i.title.to_owned(),
            options: i
                .options
                .iter()
                .map(|o| AdosOption {
                    key: o.key.to_owned(),
                    label: o.label.to_owned(),
                    text: worded(o, gender).to_owned(),
                })
                .collect(),
        })
        .collect()
}

/// The paragraphs her choices make: one for each part that has a choice, in the parts' order,
/// as (heading, text). The sentences are in the items' fixed order whatever order she picked
/// them in, and each paragraph ends with the place for her example from the room. An item or
/// an ending the table does not hold, or an item chosen twice, is an error and nothing is
/// made.
pub fn ados_paragraphs(
    choices: &[AdosChoice],
    gender: Option<GrammaticalGender>,
) -> Result<Vec<(String, String)>, String> {
    for (n, c) in choices.iter().enumerate() {
        let known = ITEMS
            .iter()
            .find(|i| i.key == c.item)
            .is_some_and(|i| i.options.iter().any(|o| o.key == c.option));
        if !known {
            return Err(format!("unknown ADOS choice {}/{}", c.item, c.option));
        }
        if choices.iter().take(n).any(|x| x.item == c.item) {
            return Err(format!("ADOS item {} chosen twice", c.item));
        }
    }
    let mut out = Vec::new();
    for (area, title) in ADOS_AREAS {
        let sentences: Vec<&str> = ITEMS
            .iter()
            .filter(|i| i.area == area)
            .filter_map(|i| {
                let c = choices.iter().find(|c| c.item == i.key)?;
                let o = i.options.iter().find(|o| o.key == c.option)?;
                Some(worded(o, gender))
            })
            .collect();
        if sentences.is_empty() {
            continue;
        }
        out.push((
            title.to_owned(),
            format!("{} {EXAMPLE_MARK}", sentences.join(" ")),
        ));
    }
    Ok(out)
}

/// Every sentence of the table, both genders: for the tests that read all fixed text.
#[must_use]
pub fn ados_fixed_texts() -> Vec<&'static str> {
    ITEMS
        .iter()
        .flat_map(|i| i.options.iter())
        .flat_map(|o| [o.male, o.female])
        .filter(|t| !t.is_empty())
        .chain([EXAMPLE_MARK])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(item: &str, option: &str) -> AdosChoice {
        AdosChoice {
            item: item.to_owned(),
            option: option.to_owned(),
        }
    }

    #[test]
    fn every_item_has_a_typical_ending_and_another_and_unique_keys() {
        let items = ados_items(None);
        for i in &items {
            assert!(i.options.len() >= 2, "{}", i.key);
            assert_eq!(i.options.first().map(|o| o.key.as_str()), Some("typical"));
            assert!(!i.area_title.is_empty(), "{}", i.key);
            let mut keys: Vec<&str> = i.options.iter().map(|o| o.key.as_str()).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), i.options.len(), "{}", i.key);
        }
        let mut keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), items.len());
    }

    #[test]
    fn the_sentences_follow_the_tables_order_and_the_childs_gender() {
        let picked = [
            choice("eye_contact", "inconsistent"),
            choice("conversation", "difficulty"),
            choice("directed_speech", "typical"),
        ];
        let male = ados_paragraphs(&picked, Some(GrammaticalGender::Male)).unwrap();
        assert_eq!(male.len(), 2);
        assert_eq!(male[0].0, "שפה ותקשורת");
        assert!(male[0].1.starts_with("דיבורו מכוון לזולת"));
        assert!(male[0].1.contains("הוא מגיב לפנייה"));
        assert!(male[0].1.ends_with(EXAMPLE_MARK));
        assert_eq!(male[1].0, "אינטראקציה חברתית הדדית");
        let female = ados_paragraphs(&picked, Some(GrammaticalGender::Female)).unwrap();
        assert!(female[0].1.starts_with("דיבורה מכוון לזולת"));
        assert!(female[0].1.contains("היא מגיבה לפנייה"));
    }

    /// The browser preview reads the same items (apps/desktop/src/web/adosItems.json).
    #[test]
    fn the_browser_preview_uses_these_items() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/desktop/src/web/adosItems.json"
        );
        let committed: Vec<AdosItem> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default())
                .unwrap_or_default();
        assert_eq!(
            committed,
            ados_items(None),
            "run: cargo run -p dv-domain --example ados_json -- apps/desktop/src/web/adosItems.json"
        );
    }

    #[test]
    fn a_limited_interest_asks_which_one() {
        let p = ados_paragraphs(&[choice("interests", "difficulty")], None).unwrap();
        assert_eq!(p[0].0, "משחק והתנהגויות סטריאוטיפיות");
        assert!(p[0].1.contains("[חסר: התחום]"));
    }

    #[test]
    fn an_unknown_or_repeated_choice_makes_nothing() {
        assert!(ados_paragraphs(&[choice("eye_contact", "nope")], None).is_err());
        assert!(ados_paragraphs(&[choice("nope", "typical")], None).is_err());
        assert!(ados_paragraphs(
            &[
                choice("eye_contact", "typical"),
                choice("eye_contact", "inconsistent")
            ],
            None
        )
        .is_err());
        assert!(ados_paragraphs(&[], None).unwrap().is_empty());
    }
}
