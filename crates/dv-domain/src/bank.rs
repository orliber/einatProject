//! Her recurring wording, by the clinical decision that calls for it (D-227).
//!
//! In her reports a decision has a fixed sentence: "the ADOS is negative", "the score does not
//! show the child's ability", "communication is primary and the behaviour masks it". So each
//! section has groups of decisions; she picks an ending, and the sentences are put in the
//! section in code, as her own paragraphs. No AI writes them and nothing is sent for them, so
//! the wording is the same in every report and no detail of another child comes along.
//!
//! The sentences are general wording that fits any child. What only she knows is left as a
//! "[חסר: …]" marker, which the finish screen lists until she writes it. What the case
//! already knows is filled in here: the child's name and age, the grammatical gender, and the
//! scores of the case's score sheets with the range the table gives them.
//!
//! The wording language: `{a|b}` is the masculine and the feminine form; `{שם}` the child's
//! name; `{key?label}` a value of the case, or the marker "[חסר: label]" when the case has
//! none.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::scores::{sheet_value, ScoreSheet};
use crate::GrammaticalGender;

/// How the chosen sentences of a group become paragraphs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Join {
    /// One paragraph, the sentences one after the other.
    Sentences,
    /// One paragraph, each on its own line (a list under a heading).
    Lines,
    /// A paragraph for each (a recommendation, a diagnosis).
    Each,
}

struct Opt {
    key: &'static str,
    label: &'static str,
    text: &'static str,
}

struct Item {
    key: &'static str,
    title: &'static str,
    options: &'static [Opt],
}

struct Group {
    key: &'static str,
    section: &'static str,
    title: &'static str,
    /// When to use it, in a few words, shown under the title.
    hint: &'static str,
    join: Join,
    /// Written before the chosen sentences, when any is chosen (a criterion's heading).
    lead: &'static str,
    /// Written after them (the place for her example).
    tail: &'static str,
    items: &'static [Item],
}

const fn o(key: &'static str, label: &'static str, text: &'static str) -> Opt {
    Opt { key, label, text }
}

/// An item with one sentence: she adds it or not.
const fn one(key: &'static str, title: &'static str, text: &'static [Opt]) -> Item {
    Item {
        key,
        title,
        options: text,
    }
}

const ADD: &str = "להוסיף";

const GROUPS: &[Group] = &[
    // ------------------------------------------------------------------ referral
    Group {
        key: "referral_opening",
        section: "referral",
        title: "משפט הפתיחה",
        hint: "גיל, מי הפנה, השאלה, ומה ההורים מבקשים.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "who_referred",
                title: "מי הפנה",
                options: &[
                    o("parents", "ביוזמת ההורים", "{שם}, {בן|בת} {age?הגיל} בעת האבחון, {הופנה|הופנתה} לאבחון ביוזמת {הוריו|הוריה} על רקע [חסר: סיבת ההפניה]."),
                    o("professional", "בהמלצת גורם מקצועי", "{שם}, {בן|בת} {age?הגיל} בעת האבחון, {הופנה|הופנתה} לאבחון בהמלצת [חסר: הגורם המפנה] בשל [חסר: סיבת ההפניה]."),
                ],
            },
            Item {
                key: "parents_ask",
                title: "מה ההורים מבקשים",
                options: &[
                    o("understand", "להעמיק את ההבנה", "ההורים מבקשים להעמיק את ההבנה סביב קשיים אלו."),
                    o("recommendations", "להדק את ההמלצות", "ההורים מבקשים להדק את ההמלצות הטיפוליות."),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ background
    Group {
        key: "background_rows",
        section: "background",
        title: "שורות הרקע עם התוויות",
        hint: "השורות בסדר הקבוע. שורה שאין בה מה לכתוב נמחקת.",
        join: Join::Lines,
        lead: "",
        tail: "",
        items: &[
            one("family", "משפחה", &[o("add", ADD, "{שם} {הינו בנם|הינה בתם} של [חסר: ההורים והמקום במשפחה].")]),
            one("pregnancy", "היריון ולידה", &[o("add", ADD, "היריון ולידה: [חסר: מהלך ההיריון והלידה].")]),
            one("eating", "אכילה", &[o("add", ADD, "אכילה: [חסר: אכילה].")]),
            one("sleep", "שינה", &[o("add", ADD, "שינה: [חסר: שינה].")]),
            one("motor", "התפתחות מוטורית", &[o("add", ADD, "התפתחות מוטורית: [חסר: אבני הדרך המוטוריות].")]),
            one("language", "שפה", &[o("add", ADD, "שפה: [חסר: התפתחות השפה].")]),
            one("toilet", "גמילה", &[o("add", ADD, "גמילה: [חסר: גמילה].")]),
            one("sensory", "רגישות תחושתית", &[o("add", ADD, "רגישות תחושתית: [חסר: רגישות תחושתית].")]),
            one("medical", "היסטוריה רפואית", &[o("add", ADD, "היסטוריה רפואית: [חסר: רקע רפואי].")]),
        ],
    },
    // ------------------------------------------------------------------ parents' description
    Group {
        key: "parents_portrait",
        section: "parents_view",
        title: "תיאור ההורים",
        hint: "נפתח בכוחות, ורק אחר כך הקושי.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("portrait", "דיוקן בתארים", &[o("add", ADD, "{שם} {מתואר|מתוארת} על ידי {הוריו|הוריה} {כילד|כילדה} [חסר: שלושה תארים].")]),
            one("more", "המשך התיאור", &[o("add", ADD, "עוד מתארים ההורים [חסר: התיאור].")]),
        ],
    },
    // ------------------------------------------------------------------ educational setting
    Group {
        key: "setting_talk",
        section: "kindergarten",
        title: "שיחה עם הצוות",
        hint: "אחריה: מפגש ופעילות מובנית, קשר עם ילדים, קשר עם הצוות, מה עוזר.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[Item {
            key: "talk",
            title: "עם מי השיחה",
            options: &[
                o("kindergarten", "גננת", "בשיחה עם גננת הגן, היא מתארת {ילד|ילדה} [חסר: התיאור של הגננת]."),
                o("teacher", "מחנכת", "בשיחה עם מחנכת הכיתה, היא מתארת {תלמיד|תלמידה} [חסר: התיאור של המחנכת]."),
            ],
        }],
    },
    // ------------------------------------------------------------------ impression
    Group {
        key: "impression",
        section: "appearance",
        title: "הופעה והתרשמות",
        hint: "מראה, קשר, שיתוף פעולה ותווך.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("as_age", "מראה", &[o("add", ADD, "{שם} {ילד|ילדה} [חסר: תארים], {נראה|נראית} כפי {גילו|גילה}.")]),
            Item {
                key: "mediation",
                title: "תווך",
                options: &[
                    o("intensive", "נדרש תווך אינטנסיבי", "לאורך האבחון נדרש תווך אינטנסיבי על מנת להשיג את שיתוף הפעולה."),
                    o("responds", "נענה לתווך", "{שם} {נענה|נענתה} לתווך, ובעזרתו {שיתף|שיתפה} פעולה לאורך האבחון."),
                ],
            },
            one("structure", "הבניה", &[o("add", ADD, "בולט כי הבניית המשימות והבהירות של ביצוען מסייעת {לו|לה} לעבוד.")]),
        ],
    },
    // ------------------------------------------------------------------ cognitive
    Group {
        key: "cognitive_openers",
        section: "cognitive",
        title: "פתיחי התחומים",
        hint: "משפט קבוע לפני התחום המילולי ולפני הביצועי.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("verbal", "פתיח מילולי", &[o("add", ADD, "באבחון המובנה נבדקו ההבנה וההבעה השפתית, תפיסה ועיבוד של תוכן שמיעתי, הסקה מילולית והפנמה של חוקים חברתיים.")]),
            one("performance", "פתיח ביצועי", &[o("add", ADD, "בתחום הביצועי נבדקו התפיסה החזותית, ההבנה הלוגית הנשענת על ערוץ חזותי והתיאום הויזו-מוטורי.")]),
        ],
    },
    Group {
        key: "score_meaning",
        section: "cognitive",
        title: "עד כמה הציון משקף את היכולת",
        hint: "ההסתייגות מהציון, ומה עושים כשאין ציון כללי.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "reflects",
                title: "הציון נמוך מהיכולת",
                options: &[
                    o("attention", "בגלל קשב ושיתוף פעולה", "בחלק מהמשימות רף התפקוד מושפע מטווחי קשב נמוכים וקשיים בשיתוף פעולה, ואינו משקף את פוטנציאל היכולות."),
                    o("communication", "בגלל התקשורת והרגש", "ציונים אלו אינם משקפים את הפוטנציאל הקוגניטיבי של {שם} ומושפעים מתפקודי התקשורת והמצב הרגשי הנלווה."),
                    o("first_person", "בגוף ראשון", "לציין כי התרשמתי {מילד חכם|מילדה חכמה}, שרף {תפקודו|תפקודה} נקבע גם על פי איכויות שיתוף הפעולה וקשיי התקשורת {שלו|שלה}."),
                ],
            },
            Item {
                key: "overall",
                title: "ציון כללי",
                options: &[
                    o("partial", "אין: העברה חלקית", "לא ניתן לקבוע את רף התפקוד הכולל של {שם} על רקע שיתוף פעולה חלקי וקבלת פרופיל תפקודי חסר."),
                    o("gap", "אין: פער בין התחומים", "לא ניתן לקבוע ציון כללי בשל פערים מובהקים בין התחום המילולי, הנמצא בטווח: {verbal_band?הטווח המילולי} ({verbal?הציון המילולי}), לבין התחום הביצועי, שנמצא בטווח: {performance_band?הטווח הביצועי} ({performance?הציון הביצועי})."),
                    o("no_gap", "יש, ואין פער", "לא נמצא פער מובהק בין התחומים השונים."),
                ],
            },
            Item {
                key: "outside_norms",
                title: "מחוץ לטווח הגיל של המבחן",
                options: &[
                    o("functional_ages", "גיל תפקודי", "המבחן הועבר מחוץ לטווח הגיל שלו, ולכן התוצאות מתוארות כגיל תפקודי ולא כציוני תקן: [חסר: הגיל התפקודי בכל תחום]."),
                    o("developmental_age", "גיל התפתחותי בחודשים", "{גילו|גילה} ההתפתחותי של {שם} בתחום [חסר: התחום] מוערך ב-[חסר: מספר החודשים] חודשים."),
                ],
            },
        ],
    },
    Group {
        key: "comprehension",
        section: "cognitive",
        title: "תת-מבחן הבנה כבדיקה חברתית",
        hint: "התשובות מפוצלות לשני סוגים, בלי קשר לציון.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[Item {
            key: "split",
            title: "ידע כללי מול יחסים בין אנשים",
            options: &[
                o("gap", "קושי בשאלות בין-אישיות", "במטלה זו {ענה|ענתה} {שם} באופן תואם על שאלות המצריכות ידע כללי, אולם {התקשה|התקשתה} לענות על שאלות העוסקות ביחסים שבין אדם לחברו. כך לדוגמא, [חסר: דוגמת תשובה]."),
                o("even", "תואם בשני הסוגים", "במטלה זו {ענה|ענתה} {שם} באופן תואם הן על שאלות המצריכות ידע כללי והן על שאלות העוסקות ביחסים שבין אדם לחברו."),
            ],
        }],
    },
    Group {
        key: "relative_place",
        section: "cognitive",
        title: "חוזק וחולשה ביחס לעצמו",
        hint: "רק מה שעולה מהציונים.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("strength", "נקודת חוזק", &[o("add", ADD, "[חסר: התחום או המטלה] מהווה נקודת חוזק מבין טווח היכולות של {שם}.")]),
            one("weakness", "נקודת חולשה", &[o("add", ADD, "[חסר: התחום או המטלה] מהווה נקודת חולשה מבין טווח היכולות של {שם}.")]),
        ],
    },
    // ------------------------------------------------------------------ communication
    Group {
        key: "ados_result",
        section: "communication",
        title: "ADOS: הצגה ותוצאה",
        hint: "משפט ההצגה, ואחריו התוצאה מול נקודת החתך.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "intro",
                title: "משפט ההצגה",
                options: &[
                    o("short", "קצר", "מבחן ADOS-2 בודק תפקוד בתחומי ההגדרה להפרעות בתקשורת על פי DSM-5: תקשורת ואינטראקציה חברתית וכן דפוסי התנהגות, עניין ופעילות."),
                    o("long", "מלא", "מבחן ADOS-2 בודק את התפקוד בתחומים שונים העונים על ההגדרה של הפרעות בתקשורת מתוך ה-DSM-5, כולל היכולת להתייחס לאחר באמצעות שפה, מחוות גוף והבעות פנים, טיב מיומנויות המשחק, איכות האינטראקציה החברתית ומידת ההדדיות הנצפית בה. להלן פירוט {תפקודו|תפקודה} התקשורתי."),
                ],
            },
            Item {
                key: "result",
                title: "התוצאה",
                options: &[
                    o("positive_number", "מעל החתך, עם המספר", "על פי מבחן זה {שם} {ענה|ענתה} לפרופיל של הפרעה על הרצף האוטיסטי. הציון הכולל {שלו|שלה} במבחן הינו {ados_total?הציון הכולל}, כאשר נקודת החתך היא {ados_cutoff?נקודת החתך}."),
                    o("negative_number", "מתחת לחתך, עם המספר", "על פי מבחן זה {שם} {אינו עונה|איננה עונה} לפרופיל של הפרעה על הרצף האוטיסטי. הציון הכולל {שלו|שלה} במבחן הינו {ados_total?הציון הכולל}, מתחת לנקודת החתך ({ados_cutoff?נקודת החתך}), ואינו עומד בקריטריון למתן אבחנה."),
                    o("positive", "מעל החתך, בלי מספר", "הציון הכולל של {שם} גבוה מנקודת החתך, ומצביע על קיומה של הפרעה בתקשורת המאופיינת ברמת סימפטומים [חסר: רמת הסימפטומים]."),
                    o("negative", "מתחת לחתך, בלי מספר", "הציון הכולל של {שם} אינו עובר את נקודת החתך לצורך קביעת ומתן האבחנה של ASD, ומצביע על רמת סימפטומים נמוכה."),
                ],
            },
        ],
    },
    Group {
        key: "language_case",
        section: "communication",
        title: "שפה גבוהה או פער שפתי",
        hint: "משפט המעבר מהשפה המבנית לפרגמטיקה.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "transition",
                title: "סוג המקרה",
                options: &[
                    o("high_language", "שפה גבוהה", "על אף ההבנה השפתית הגבוהה {שלו|שלה}, הידע המילולי הרחב אינו מסייע {לו|לה} ואינו משמש ערוץ פרגמטי {עבורו|עבורה}."),
                    o("language_gap", "פער שפתי", "לצד הפער השפתי קיימים קשיים פרגמטיים, הבאים לידי ביטוי בפער בין שיח מתוך תחומי ההתעניינות של {שם} לבין שיח מתחומי העניין של האחר."),
                ],
            },
            one("retrieval", "קושי בשליפה", &[o("add", ADD, "קיים קושי בהעברת מסר מילולי רציף ובשליפה. במצבים אלו נראה כי {שם} {מחזיק בתוכו|מחזיקה בתוכה} את הרעיון {שברצונו|שברצונה} לבטא, אולם {מתקשה|מתקשה} להביע אותו באופן שוטף.")]),
        ],
    },
    Group {
        key: "attribution",
        section: "communication",
        title: "ייחוס של סימן לגורם אחר",
        hint: "כשהסימן אינו תקשורתי במקורו: הוא נכתב יחד עם מה שמסביר אותו.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("eye_contact_attention", "קשר עין: קשבי", &[o("add", ADD, "קשר העין אינו עקבי ומותנה בהיסח דעת קשבי: כאשר {שם} {מוסח|מוסחת} ויזואלית, גם קשר העין מופנה לכיוון הגרייה.")]),
            one("sparse_language", "שיח ומשחק דלים: שפתי", &[o("add", ADD, "המשחק דל וקונקרטי בהתאם לפונקציה השפתית, וההבעה והפרגמטיקה מושפעות מהפערים הסמנטיים.")]),
            one("repetition_processing", "משפט חוזר: עיבוד", &[o("add", ADD, "החזרה על המשפט סייעה לתהליך עיבוד המידע עד לשליפת התשובה.")]),
            one("avoidance_anxiety", "הימנעות: חרדה", &[o("add", ADD, "ההימנעות קשורה למצוקה ולחרדה ולא לחוסר עניין באחר.")]),
            one("opposition_setting", "התנגדות: התמתנה באחד על אחד", &[o("add", ADD, "ההתנגדות התמתנה נוכח אינטראקציה פרטנית.")]),
        ],
    },
    Group {
        key: "screening",
        section: "communication",
        title: "ASRS",
        hint: "משפט ההצגה, התוצאה מול הסף, והמעבר ל-ADOS.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("intro", "משפט ההצגה", &[o("add", ADD, "ב-ASRS היגדים שונים הנוגעים למוטיבציה חברתית, הבנה חברתית, נוקשות ותחומים נוספים הנוגעים לקשיי תקשורת. תוצאת T של 60 ומעלה מעלה חשד לקשיי תקשורת.")]),
            Item {
                key: "result",
                title: "התוצאה",
                options: &[
                    o("below", "מתחת לסף", "ממצאי ה-ASRS לא העלו חשד מובהק לקשיי תקשורת, כאשר התוצאה הכוללת של {שם} אינה עוברת את הרף הקליני (T כולל = {asrs_total?התוצאה הכוללת})."),
                    o("above", "מעל הסף", "התוצאה הכוללת של {שם} על פי דיווח ההורים עוברת את סף המובהקות (T כולל = {asrs_total?התוצאה הכוללת}) ומצביעה על מנעד רחב של סימפטומים."),
                ],
            },
            one("to_ados", "המעבר ל-ADOS", &[o("add", ADD, "כדי להוסיף ולהעמיק את בחינת תחום התקשורת, הועבר מבחן ה-ADOS-2.")]),
        ],
    },
    // ------------------------------------------------------------------ adaptive
    Group {
        key: "abas",
        section: "adaptive",
        title: "ABAS: משפט התוצאה",
        hint: "הציונים והטווחים נלקחים מהטבלה שבתיק.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("result", "הצגה ותוצאה", &[o("add", ADD, "על מנת לבחון את {תפקודו|תפקודה} המסתגל של {שם} מילאו {הוריו|הוריה} את ה-{abas_name?שם הכלי}, אשר בוחן תפקוד יומיומי בתחום המושגי (ידע כללי וויסות), החברתי (חברה ומשחק) והמעשי (עצמאות והתמצאות). {תפקודו|תפקודה} המסתגל הכולל של {שם} מצוי בטווח: {abas_gac_band?הטווח הכללי} (GAC={abas_gac?הציון הכללי}), כאשר התחום החברתי נמצא בטווח: {abas_social_band?הטווח החברתי} ({abas_social?הציון החברתי}), התחום המושגי בטווח: {abas_conceptual_band?הטווח המושגי} ({abas_conceptual?הציון המושגי}) והתחום המעשי בטווח: {abas_practical_band?הטווח המעשי} ({abas_practical?הציון המעשי}).")]),
            one("no_gaps", "בלי פערים", &[o("add", ADD, "ללא פערים בין התחומים.")]),
        ],
    },
    // ------------------------------------------------------------------ DSM-5
    Group {
        key: "dsm_opening",
        section: "dsm",
        title: "DSM-5: משפט הפתיחה",
        hint: "לפי ההכרעה שלך.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[Item {
            key: "opening",
            title: "ההכרעה",
            options: &[
                o("met_short", "עונה (נוסח קצר)", "לאור כל זאת, {שם} {עונה|עונה} על הקריטריונים להפרעה בספקטרום האוטיסטי על פי ה-DSM-5:"),
                o("met_full", "עונה (נוסח מלא)", "מכלל המידע שנאסף באבחון הנוכחי עולה כי התמונה הקלינית וההתפתחותית של {שם} תואמת אבחנה של הפרעה בספקטרום האוטיסטי (Autism Spectrum Disorder; 299.00 F84.0) על פי הקריטריונים הבאים:"),
                o("not_met", "אינו עונה", "לאור כל זאת, {שם} {אינו עונה|איננה עונה} על הקריטריונים להפרעה בספקטרום האוטיסטי על פי ה-DSM-5:"),
            ],
        }],
    },
    Group {
        key: "dsm_a",
        section: "dsm",
        title: "DSM-5: תקשורת ואינטראקציה חברתית",
        hint: "שלושת הסעיפים. אחרי כל אחד כדאי להוסיף את הממצא מהחדר.",
        join: Join::Lines,
        lead: "1. לקות עקבית ומתמשכת בתקשורת חברתית ובאינטראקציה חברתית, המתבטאת בכל הסעיפים הבאים:",
        tail: "",
        items: &[
            Item {
                key: "reciprocity",
                title: "הדדיות חברתית-רגשית",
                options: &[
                    o("met", "מתקיים", "- לקות בהדדיות חברתית-רגשית: קושי באינטראקציה חברתית, הדדיות רגשית, קושי בקיום מעגלי שיח שוטפים."),
                    o("not_met", "לא מתקיים", "- לקות בהדדיות חברתית-רגשית: ישנו רצף באינטראקציה חברתית, הדדיות רגשית, ללא קושי בקיום מעגלי שיח שוטפים."),
                ],
            },
            Item {
                key: "nonverbal",
                title: "תקשורת לא מילולית",
                options: &[
                    o("met", "מתקיים", "- לקות בהתנהגויות תקשורתיות לא מילוליות: חסר בשילוב תקשורת מילולית עם תקשורת לא מילולית."),
                    o("not_met", "לא מתקיים", "- לקות בהתנהגויות תקשורתיות לא מילוליות: ישנה אינטגרציה של תקשורת מילולית עם תקשורת לא מילולית."),
                ],
            },
            Item {
                key: "relationships",
                title: "מערכות יחסים",
                options: &[
                    o("met", "מתקיים", "- לקות בפיתוח, שימור והבנה של מערכות יחסים: קושי בפיתוח ותחזוקה של מערכות יחסים מתאימות לרמה ההתפתחותית ולגיל, מעבר ליחסים עם המטפלים הראשיים. קשיים בהתאמת ההתנהגות לקונטקסט החברתי."),
                    o("not_met", "לא מתקיים", "- לקות בפיתוח, שימור והבנה של מערכות יחסים: [חסר: היכולת שנצפתה, והגורם האחר שמסביר את הקושי]."),
                ],
            },
        ],
    },
    Group {
        key: "dsm_b",
        section: "dsm",
        title: "DSM-5: דפוסים מוגבלים וחזרתיים",
        hint: "לאבחנה נדרשים לפחות שניים מהארבעה.",
        join: Join::Lines,
        lead: "2. דפוסים מוגבלים וחזרתיים של התנהגות, תחומי עניין או פעילויות, כפי שבאים לידי ביטוי לפחות בשניים מהסעיפים הבאים:",
        tail: "",
        items: &[
            Item {
                key: "stereotyped",
                title: "תנועות, חפצים או דיבור חזרתיים",
                options: &[
                    o("met", "מתקיים", "- תנועות, שימוש בחפצים או דיבור סטריאוטיפיים או חזרתיים: [חסר: הביטוי שנצפה]."),
                    o("not_met", "לא נצפה", "- תנועות, שימוש בחפצים או דיבור סטריאוטיפיים או חזרתיים: לא נצפו."),
                ],
            },
            Item {
                key: "sameness",
                title: "התעקשות על אותו דבר",
                options: &[
                    o("met", "מתקיים", "- התעקשות על אותו דבר, היצמדות לא גמישה לרוטינות או דפוסים רוטיניים של התנהגות מילולית או לא מילולית: [חסר: הביטוי שנצפה]."),
                    o("not_met", "לא נצפה", "- התעקשות על אותו דבר, היצמדות לא גמישה לרוטינות או דפוסים רוטיניים של התנהגות מילולית או לא מילולית: לא נצפתה."),
                ],
            },
            Item {
                key: "interests",
                title: "תחומי עניין מוגבלים",
                options: &[
                    o("met", "מתקיים", "- תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג: [חסר: תחום העניין]."),
                    o("not_met", "לא עלו", "- תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג: לא עלו."),
                ],
            },
            Item {
                key: "sensory",
                title: "תגובתיות לקלט תחושתי",
                options: &[
                    o("met", "מתקיים", "- תגובתיות-יתר או תגובתיות מופחתת לקלט תחושתי, או עניין חריג בהיבטים תחושתיים של הסביבה: [חסר: הביטוי שנצפה]."),
                    o("not_met", "לא נצפה", "- תגובתיות-יתר או תגובתיות מופחתת לקלט תחושתי, או עניין חריג בהיבטים תחושתיים של הסביבה: לא נצפתה."),
                ],
            },
        ],
    },
    Group {
        key: "dsm_rest",
        section: "dsm",
        title: "DSM-5: סעיפים 3 עד 5 ומשפט הנעילה",
        hint: "הופעה מוקדמת, פגיעה בתפקוד, והאם יש הסבר טוב יותר.",
        join: Join::Lines,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "early_and_function",
                title: "סעיפים 3 ו-4",
                options: &[
                    o("met", "מתקיימים", "3. הסימנים הופיעו בילדות המוקדמת, אך התגלותם המלאה מגיעה עם התקדמות הדרישות החברתיות על פי הגיל.\n4. שילוב הסימפטומים מגביל את התפקוד היום יומי."),
                    o("not_relevant", "לא רלוונטיים", "3-4. הסעיפים אינם רלוונטיים."),
                ],
            },
            Item {
                key: "not_better_explained",
                title: "סעיף 5",
                options: &[
                    o("met", "לא מוסבר טוב יותר", "5. לקויות חברתיות-תקשורתיות אלו אינן מוסברות טוב יותר על ידי אבחנה של מוגבלות שכלית או עיכוב התפתחותי כללי."),
                    o("met_with_delay", "יש עיכוב, והוא אינו מסביר", "5. לקויות חברתיות-תקשורתיות אלו אינן מוסברות טוב יותר על ידי אבחנה של מוגבלות שכלית או עיכוב התפתחותי כללי: היכולות התקשורתיות של {שם} נמוכות מהמצופה {לגילו|לגילה} ההתפתחותי. כמו כן, דפוסי ההתנהגות החזרתיים והפרופיל החושי אינם מוסברים על ידי עיכוב זה."),
                ],
            },
            Item {
                key: "closing",
                title: "משפט הנעילה",
                options: &[
                    o("asd", "ASD", "לסיכום, {תפקודו|תפקודה} של {שם} עונה לקריטריונים של ה-DSM-5 להפרעת תקשורת ראשונית ברצף האוטיזם (ASD)."),
                    o("not_asd_secondary", "לא ASD, עם קשיים משניים", "לסיכום, {תפקודו|תפקודה} של {שם} אינו עונה לקריטריונים של ה-DSM-5 להפרעת תקשורת ראשונית ברצף האוטיזם (ASD), עם כי קיימים קשיי תקשורת משניים."),
                    o("not_asd", "לא ASD", "לסיכום, {תפקודו|תפקודה} של {שם} אינו עונה לקריטריונים של ה-DSM-5 להפרעת תקשורת ראשונית ברצף האוטיזם (ASD)."),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ emotional
    Group {
        key: "emotional_frame",
        section: "emotional",
        title: "שמונה המשבצות של הפרק הרגשי",
        hint: "בסדר הקבוע: דיוקן, מצב, קטבים, טריגר, חוויה, ביטוי, מה תומך, הורים.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            one("portrait", "1. דיוקן חם", &[o("add", ADD, "{שם} {ילד|ילדה} [חסר: שלושה או ארבעה תארים].")]),
            one("arrival", "2. המצב שבו הגיע לאבחון", &[o("add", ADD, "לאבחון {הגיע|הגיעה} {שם} [חסר: המצב הרגשי בהגעה].")]),
            Item {
                key: "poles",
                title: "3. הקטבים",
                options: &[
                    o("contact", "דפוס קשר מתנגד מול פתוח", "{הוא נע|היא נעה} בין דפוס קשר מתנגד לבין דפוס קשר פתוח ונינוח."),
                    o("toddler", "נינוחות מול דריכות", "{מצבו|מצבה} הרגשי נע בין נינוחות וחקירה לבין דריכות ותסכול עוצמתיים."),
                ],
            },
            Item {
                key: "trigger",
                title: "4. הטריגר",
                options: &[
                    o("distress", "מצוקה מול ביטחון", "במצבים בהם רמות המצוקה {שלו|שלה} גבוהות, {הוא מגיב|היא מגיבה} ב[חסר: התגובה] או לחילופין בהתכנסות בתוך {עצמו|עצמה}, השתתקות והימנעות. לצד זאת, במצבים בהם {חש בטוח ונינוח|חשה בטוחה ונינוחה}, עולה דפוס רגשי של פתיחות, שיתוף, הישענות על האחר, הקשבה ואמפתיה."),
                    o("structured", "מובנה מול ספונטני", "נראה כי במצבים מובנים, כאלו המפחיתים את המגע הנשען על ספונטאניות הדדית, {מצליח|מצליחה} {שם} להפגין יכולות טובות והצלחות ביצוע."),
                ],
            },
            Item {
                key: "inner",
                title: "5. החוויה הפנימית",
                options: &[
                    o("wants_contact", "רצון בקשר, חסרים כלים", "{שם} {מרשים כבעל|מרשימה כבעלת} נכונות ורצון בקשר בינאישי, אך נראה כי עדיין {חסר|חסרה} כלים מספיקים."),
                    o("no_sense", "מצבים שנותרים בלי פשר", "בתוך האינטראקציה עם הזולת ישנם מצבים הנותרים {עבורו|עבורה} ללא פשר רגשי וללא הבנה של {חלקו|חלקה} במעגלי ההדדיות."),
                    o("ability_no_anchor", "היכולת אינה עוגן", "על אף {חוכמתו|חוכמתה}, היכולות השכליות הגבוהות אינן משמשות {עבורו|עבורה} עוגן ואינן מבססות תחושה של הצלחה."),
                    o("not_communication", "הנסיגה אינה תקשורתית", "הנסיגה התפקודית במצבים אלו אינה נובעת מחוסר הדדיות ולקות בתקשורת, אלא קשורה למגע עם תחושות מציפות של [חסר: התחושות]."),
                ],
            },
            one("behaviour", "6. הביטוי בהתנהגות", &[o("add", ADD, "במצבים אלו {נותר|נותרת} {שם} בחוסר אונים שבא לידי ביטוי ב[חסר: הביטוי בהתנהגות] או לחילופין ב[חסר: ביטוי אחר].")]),
            Item {
                key: "support",
                title: "7. מה תומך בפרשנות",
                options: &[
                    o("projective", "CAT, HTP ומשחק", "מבחני CAT, HTP והתכנים שעלו במשחק תמכו בכך והעלו [חסר: התמות שעלו]."),
                    o("cat", "CAT בלבד", "במבחן ה-CAT עלו תמות של [חסר: התמות שעלו]."),
                    o("thesis", "משפט התזה (הערכה רגשית)", "במבחני השלכה (CAT), תצפית על משחק ותצפית משפחתית מתקבלת תמונה המצביעה על קונפליקט פנימי בין [חסר: צד אחד] לצד [חסר: הצד השני]."),
                ],
            },
            Item {
                key: "parents",
                title: "8. ההורים",
                options: &[
                    o("supportive", "סביבה תומכת ומכילה", "{שם} {גדל|גדלה} בסביבה משפחתית תומכת ומכילה, עם זוג הורים מסורים מאוד וקשובים."),
                    o("close", "קשר קרוב ובטוח", "קיים קשר קרוב בין {שם} {להוריו|להוריה}, {הוא מרגיש בטוח|היא מרגישה בטוחה} בנוכחותם."),
                    o("caring", "הורים דואגים ואכפתיים", "התרשמתי מזוג הורים דואג ואכפתי, שמקיף את {שם} במכלול העזרה {שהוא זקוק|שהיא זקוקה} לה."),
                ],
            },
            one("parents_need", "8. הצורך של ההורים", &[o("add", ADD, "ההורים זקוקים אף הם לליווי והדרכת הורים, [חסר: מוקד ההדרכה].")]),
        ],
    },
    Group {
        key: "cbcl",
        section: "emotional",
        title: "CBCL: משפט ההצגה",
        hint: "רק כשמולא.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[one("intro", "משפט ההצגה", &[o("add", ADD, "ה-CBCL (אכנבך) מאבחן קשיים התנהגותיים על פני שתי קבוצות: התנהגויות מופנמות (חרדה, דיכאון, תלונות סומטיות ונסיגה חברתית) והתנהגויות מוחצנות (קשב ותוקפנות), ובנוסף מגדיר את הקשיים ההתנהגותיים על פי האבחנות המקובלות ב-DSM.")])],
    },
    // ------------------------------------------------------------------ family observation
    Group {
        key: "dyads",
        section: "family_observation",
        title: "תצפית לפי דיאדות",
        hint: "כל דיאדה בשורה משלה: מה נצפה, ומה זה מלמד על הקשר.",
        join: Join::Each,
        lead: "",
        tail: "",
        items: &[
            one("mother", "אם וילד/ה", &[o("add", ADD, "אם ו{ילד|ילדה}: [חסר: מה נצפה במשחק המשותף ובקשר].")]),
            one("father", "אב וילד/ה", &[o("add", ADD, "אב ו{ילד|ילדה}: [חסר: מה נצפה במשחק המשותף ובקשר].")]),
            one("together", "המשפחה יחד", &[o("add", ADD, "המשפחה יחד: [חסר: מה נצפה כשכולם בחדר, ומה השתנה].")]),
        ],
    },
    // ------------------------------------------------------------------ summary
    Group {
        key: "synthesis",
        section: "summary",
        title: "משפט הסינתזה: מה ראשוני ומה משני",
        hint: "הלב של הסיכום. לפי ההכרעה שלך.",
        join: Join::Sentences,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "primary",
                title: "מה ראשוני",
                options: &[
                    o("communication_masked", "התקשורת ראשונית, ההתנהגות ממסכת", "דפוסי ההתנגדות של {שם} למפגש עם המציאות מסווים את לקות התקשורת הראשונית ומשאירים ניחוח של קשיי התנהגות."),
                    o("emotional", "הרגש ראשוני", "הנסיגה התפקודית של {שם} אינה נובעת מחוסר הדדיות ולקות בתקשורת, אלא קשורה למגע עם תחושות מציפות של [חסר: התחושות]."),
                    o("anxiety_axis", "החרדה בציר ראשון", "אני מתרשמת כי מרכיבי החרדה נמצאים בציר ראשון המשפיע על {תפקודו|תפקודה} של {שם}."),
                ],
            },
            one("not_provocation", "ההתנגדות על בסיס נוקשות חשיבתית, לא פרובוקציה", &[o("add", ADD, "במצבים אלו עולים דפוסי התנהגות מתנגדים על בסיס נוקשות חשיבתית ולא מתוך פרובוקציה.")]),
            one("resources", "התקשורת ראשונית: לשם להפנות את הטיפול", &[o("add", ADD, "חשוב לציין כי לקות התקשורת הראשונית היא זו העומדת בבסיס הקושי התפקודי, ולכן יש להפנות משאבים טיפוליים לעבודה על פערים אלו.")]),
            one("order", "סדר ההתערבות", &[o("add", ADD, "אני ממליצה בשלב ראשון על [חסר: הצעד הראשון], ועל [חסר: הצעד הבא] [חסר: מתי].")]),
            one("open_door", "דלת פתוחה למעקב", &[o("add", ADD, "עם זאת, לאור [חסר: מה מעורר את החשד] מומלץ לעקוב אחר החשד להפרעה בתקשורת, ובמידה וזה מתחזק גם במסגרות החינוכיות ובטיפולים, יש לחזור למעקב פסיכולוגי בסוגיה זו.")]),
            Item {
                key: "leading_recommendation",
                title: "ההמלצה המרכזית בפרוזה",
                options: &[
                    o("setting", "מסגרת", "לאור כל זאת מומלץ בחום על [חסר: המסגרת המומלצת]."),
                    o("therapy", "טיפול והדרכת הורים", "לאור הכתוב, נראה כי {שם} {יוכל|תוכל} להיתרם ממסגרת של טיפול פסיכולוגי התפתחותי, שילווה בהדרכת הורים רציפה ואינטנסיבית."),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ diagnoses
    Group {
        key: "diagnoses",
        section: "diagnoses",
        title: "שורות האבחנה",
        hint: "מה שמחוץ לאבחון הנוכחי נכתב כחשד, עם הפניה בהמלצות.",
        join: Join::Each,
        lead: "",
        tail: "",
        items: &[
            one("asd", "ASD", &[o("add", ADD, "הפרעה בספקטרום האוטיסטי (Autism Spectrum Disorder; 299.00 F84.0).")]),
            Item {
                key: "language",
                title: "שפה",
                options: &[
                    o("delay", "חשד לעיכוב שפתי", "חשד לעיכוב שפתי."),
                    o("disorder", "חשד ללקות שפה", "חשד ללקות שפה."),
                    o("learning", "חשד ללקות למידה שפתית", "חשד ללקות למידה שפתית."),
                ],
            },
            one("attention", "קשב", &[o("add", ADD, "חשד להפרעת קשב.")]),
            one("anxiety", "חרדה", &[o("add", ADD, "נטייה לחרדה.")]),
        ],
    },
    // ------------------------------------------------------------------ recommendations
    Group {
        key: "recommendations",
        section: "recommendations",
        title: "בנק ההמלצות",
        hint: "בסדר הקבוע: מסגרת, ועדה, טיפול רגשי והורים, קבוצה, פרה-רפואי, רפואי, מעקב, ביטוח לאומי.",
        join: Join::Each,
        lead: "",
        tail: "",
        items: &[
            Item {
                key: "setting",
                title: "מסגרת חינוכית",
                options: &[
                    o("small_kindergarten", "גן קטן תקשורתי", "שילוב בגן קטן התואם את {צרכיו|צרכיה} התקשורתיים, כולל התאמת מערך טיפולי תומך {בו ובהוריו|בה ובהוריה}."),
                    o("daycare", "מעון יום תקשורתי", "מעון יום תקשורתי בשנת הלימודים הקרובה."),
                    o("either", "מסגרת מותאמת או סל שילוב", "השמה במסגרת חינוכית התואמת את {צרכיו|צרכיה} או לחילופין סייעת צמודה וסל שילוב אינטנסיבי בכיתה רגילה."),
                    o("regular_with_support", "מסגרת רגילה עם סל שילוב", "לימודים במסגרת רגילה עם סל שילוב הכולל סייעת וקבוצה למיומנויות חברתיות."),
                    o("first_grade_regular", "כיתה א' רגילה עם סל שילוב", "עלייה לכיתה א' רגילה בליווי סל שילוב תומך."),
                    o("first_grade_small", "כיתה א' קטנה", "עלייה לכיתה א' קטנה עם סיוע מקיף."),
                    o("another_year", "שנה נוספת בגן חובה", "שנה נוספת בגן חובה בליווי סייעת צמודה."),
                ],
            },
            one("committee", "ועדה", &[o("add", ADD, "פנייה לוועדת אפיון וזכאות.")]),
            Item {
                key: "therapy",
                title: "טיפול רגשי",
                options: &[
                    o("weekly", "טיפול שבועי והדרכת הורים", "טיפול פסיכולוגי שבועי ל{שם} והדרכת הורים."),
                    o("dyadic", "טיפול דיאדי והדרכת הורים", "טיפול פסיכולוגי דיאדי ל{שם} והדרכת הורים."),
                    o("parents_only", "הדרכת הורים", "הדרכת הורים רציפה."),
                ],
            },
            one("social_group", "קבוצה חברתית", &[o("add", ADD, "קבוצת מיומנויות חברתיות.")]),
            Item {
                key: "speech",
                title: "קלינאית תקשורת",
                options: &[
                    o("pragmatic", "עם דגש פרגמטי", "טיפול של קלינאית תקשורת עם דגש פרגמטי."),
                    o("communication", "עם דגש על מיומנויות התקשורת", "טיפול של קלינאית תקשורת עם דגש על מיומנויות התקשורת."),
                ],
            },
            one("occupational", "ריפוי בעיסוק", &[o("add", ADD, "טיפול בריפוי בעיסוק.")]),
            one("psychodidactic", "אבחון פסיכודידקטי", &[o("add", ADD, "בכיתה ב', אבחון פסיכודידקטי לבירור החשד ללקות למידה.")]),
            Item {
                key: "attention",
                title: "קשב",
                options: &[
                    o("neurological", "מעקב נוירולוגי", "מעקב נוירולוגי לבירור הקשב."),
                    o("psychiatric", "הערכה פסיכיאטרית", "הערכה פסיכיאטרית במידת הצורך."),
                ],
            },
            one("neurologist", "השלמת האבחון אצל נוירולוג", &[o("add", ADD, "חזרה לנוירולוג להשלמת תהליך האבחון.")]),
            Item {
                key: "follow_up",
                title: "מעקב",
                options: &[
                    o("dated", "מעקב עם מועד", "מעקב פסיכולוגי לבחינת התקשורת לקראת [חסר: חודש ושנה]."),
                    o("conditional", "לשקול בתנאי", "יש לשקול [חסר: הצעד] במידה ו[חסר: התנאי]."),
                ],
            },
            one("insurance", "ביטוח לאומי (רק עם אבחנה)", &[o("add", ADD, "פנייה לביטוח לאומי למיצוי זכויות סוציאליות.")]),
        ],
    },
];

/// The fixed descriptions of the Wechsler tasks (her wording), by measure key. A subtest with
/// none gets the plain sentence.
const TASKS: &[(&str, &str)] = &[
    ("information", "במטלה שבחנה ידע כללי על בסיס שליפה של מושג,"),
    ("vocabulary", "במטלת אוצר מילים, בה {נדרש|נדרשה} להגדיר מונחים באמצעות חשיבה אינטגרטיבית והעברת מסר מילולי מופשט,"),
    ("comprehension", "במשימה שבדקה הבנה מתוך הקשר חברתי,"),
    ("block_design", "במטלה שכללה פירוק וחיבור של דגמים בהתבסס על בניה של מודלים מופשטים מקוביות קטנות,"),
    ("matrix", "במטלה שבחנה את מידת ההבנה של הקשר הקיים בין גירויים ויזואליים שונים,"),
    ("picture_concepts", "במטלה הבוחנת את מידת ההבנה של הקשר הקיים בין גירויים ויזואליים, בהתבסס על משמעות סמנטית,"),
    ("coding", "במטלה המשלבת שימוש בכלי כתיבה ובוחנת טווחי קשב ויכולת לעיבוד של מידע סדרתי, תוך שילוב יכולות גרפו-מוטוריות,"),
    ("animal_coding", "במטלה המשלבת שימוש בכלי כתיבה ובוחנת טווחי קשב ויכולת לעיבוד של מידע סדרתי, תוך שילוב יכולות גרפו-מוטוריות,"),
];

/// The Wechsler subtests of the verbal side, by measure key; every other subtest is on the
/// performance side.
const VERBAL_TASKS: &[&str] = &[
    "information",
    "vocabulary",
    "comprehension",
    "similarities",
    "word_reasoning",
    "receptive_vocabulary",
    "picture_naming",
];

/// The Wechsler tests whose task sentences are built from the case's sheet.
const WECHSLER: &[&str] = &["wppsi_iii", "wppsi_iv", "wisc_v"];
const ABAS: &[&str] = &["abas_2", "abas_3"];

/// The marker that ends a paragraph of task sentences: what she saw in the tasks.
pub const TASK_MARK: &str = "כך לדוגמא, [חסר: תצפית ודוגמת תשובה מהמטלות].";

/// One ending of a decision, worded for the case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BankOption {
    pub key: String,
    /// The few words on the button.
    pub label: String,
    /// The sentence as it will be written.
    pub text: String,
}

/// One clinical decision and its endings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BankItem {
    pub key: String,
    pub title: String,
    pub options: Vec<BankOption>,
}

/// The decisions of one kind in one section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BankGroup {
    pub key: String,
    /// The key of the report section it writes into.
    pub section: String,
    pub title: String,
    pub hint: String,
    pub items: Vec<BankItem>,
    /// How the chosen sentences become paragraphs.
    pub join: BankJoin,
    /// Written before the chosen sentences, when any is chosen (a criterion's heading).
    pub lead: String,
    /// Written after them (the place for her example).
    pub tail: String,
}

/// How the chosen sentences of a group become paragraphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BankJoin {
    /// One paragraph, the sentences one after the other.
    #[default]
    Sentences,
    /// One paragraph, each on its own line (a list under a heading).
    Lines,
    /// A paragraph for each (a recommendation, a diagnosis).
    Each,
}

/// One choice of hers: a group, a decision in it, and the ending she picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BankChoice {
    pub group: String,
    pub item: String,
    pub option: String,
}

/// What the case knows, for the wording.
#[derive(Debug, Clone, Default)]
pub struct BankContext<'a> {
    pub gender: Option<GrammaticalGender>,
    /// The child's first name. `None`: "הילד" or "הילדה".
    pub name: Option<&'a str>,
    /// The child's age in words ("5 שנים ו-4 חודשים").
    pub age: Option<String>,
    /// The case's score sheets.
    pub sheets: &'a [ScoreSheet],
}

impl BankContext<'_> {
    fn female(&self) -> bool {
        self.gender == Some(GrammaticalGender::Female)
    }

    fn name(&self) -> &str {
        match self.name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => n,
            None if self.female() => "הילדה",
            None => "הילד",
        }
    }

    /// The values of the case the sentences name: scores, ranges, the age.
    fn values(&self) -> BTreeMap<&'static str, String> {
        let mut out = BTreeMap::new();
        if let Some(age) = &self.age {
            out.insert("age", age.clone());
        }
        // The sentences of the questionnaires say "the parents": a sheet the educational
        // staff filled is never worded as theirs.
        let by_parents: Vec<ScoreSheet> = self
            .sheets
            .iter()
            .filter(|s| s.rater != Some(crate::scores::Rater::Teacher))
            .cloned()
            .collect();
        let mut put = |key: &'static str, band_key: &'static str, inst: &[&str], measure: &str| {
            if let Some((value, band)) = sheet_value(&by_parents, inst, measure) {
                out.insert(key, value);
                if !band.is_empty() {
                    out.insert(band_key, band);
                }
            }
        };
        put("abas_gac", "abas_gac_band", ABAS, "gac");
        put("abas_social", "abas_social_band", ABAS, "social");
        put(
            "abas_conceptual",
            "abas_conceptual_band",
            ABAS,
            "conceptual",
        );
        put("abas_practical", "abas_practical_band", ABAS, "practical");
        put("asrs_total", "asrs_total_band", &["asrs"], "total");
        put("ados_total", "ados_total_band", &["ados_2"], "total");
        // The verbal and the performance side, where the test has the two (WPPSI-III).
        put("verbal", "verbal_band", &["wppsi_iii"], "viq");
        put("performance", "performance_band", &["wppsi_iii"], "piq");
        if let Some(v) = out.get("verbal").cloned() {
            out.insert("verbal", format!("VIQ {v}"));
        }
        if let Some(v) = out.get("performance").cloned() {
            out.insert("performance", format!("PIQ {v}"));
        }
        if let Some(s) = self.sheets.iter().find(|s| s.instrument == "ados_2") {
            if let Some(c) = s.cutoff {
                out.insert("ados_cutoff", crate::scores::fmt_value(c));
            }
        }
        if let Some(s) = by_parents
            .iter()
            .find(|s| ABAS.contains(&s.instrument.as_str()))
        {
            let name = if s.instrument == "abas_2" {
                "ABAS-II"
            } else {
                "ABAS-3"
            };
            out.insert("abas_name", name.to_owned());
        }
        out
    }
}

/// `text` worded for the case: the gendered forms, the name and the values.
fn render(text: &str, ctx: &BankContext<'_>, values: &BTreeMap<&'static str, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let Some(close) = after.find('}') else {
            out.push_str(after);
            return out;
        };
        let inner = after.get(1..close).unwrap_or_default();
        if let Some((male, female)) = inner.split_once('|') {
            out.push_str(if ctx.female() { female } else { male });
        } else if inner == "שם" {
            // With no name in the case the child is "הילד": after "ל", "ב" or "כ" the
            // article folds into the prefix ("לילד", not "להילד").
            let name = ctx.name();
            let prefixed = ctx.name.map(str::trim).is_none_or(str::is_empty)
                && ["ל", "ב", "כ"].iter().any(|p| {
                    out.strip_suffix(p)
                        .is_some_and(|b| b.is_empty() || b.ends_with([' ', '\n', '(']))
                });
            out.push_str(if prefixed {
                name.strip_prefix('ה').unwrap_or(name)
            } else {
                name
            });
        } else if let Some((key, label)) = inner.split_once('?') {
            match values.get(key) {
                Some(v) => out.push_str(v),
                None => {
                    out.push_str("[חסר: ");
                    out.push_str(label);
                    out.push(']');
                }
            }
        }
        rest = after.get(close + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

fn view(g: &Group, ctx: &BankContext<'_>, values: &BTreeMap<&'static str, String>) -> BankGroup {
    BankGroup {
        key: g.key.to_owned(),
        section: g.section.to_owned(),
        title: g.title.to_owned(),
        hint: g.hint.to_owned(),
        items: g
            .items
            .iter()
            .map(|i| BankItem {
                key: i.key.to_owned(),
                title: i.title.to_owned(),
                options: i
                    .options
                    .iter()
                    .map(|o| BankOption {
                        key: o.key.to_owned(),
                        label: o.label.to_owned(),
                        text: render(o.text, ctx, values),
                    })
                    .collect(),
            })
            .collect(),
        join: match g.join {
            Join::Sentences => BankJoin::Sentences,
            Join::Lines => BankJoin::Lines,
            Join::Each => BankJoin::Each,
        },
        lead: render(g.lead, ctx, values),
        tail: render(g.tail, ctx, values),
    }
}

/// The task sentences of a Wechsler sheet (her two-part subtest sentence, the first part):
/// what the task asks, the range the table gives the score, and the score in brackets. One
/// group for the verbal side and one for the performance side, each ending with the place
/// for what she saw. The numbers and the ranges are the sheet's: nothing is typed again.
fn task_groups(ctx: &BankContext<'_>, values: &BTreeMap<&'static str, String>) -> Vec<BankGroup> {
    let Some(sheet) = ctx
        .sheets
        .iter()
        .find(|s| WECHSLER.contains(&s.instrument.as_str()))
    else {
        return Vec::new();
    };
    let one_sheet = std::slice::from_ref(sheet);
    let subtests = crate::scores::subtests_of(sheet);
    let mut verbal = Vec::new();
    let mut performance = Vec::new();
    for (key, name) in subtests {
        let Some((value, band)) = sheet_value(one_sheet, &[sheet.instrument.as_str()], &key) else {
            continue;
        };
        if band.is_empty() {
            continue;
        }
        let task = TASKS
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(|| format!("בתת-המבחן {name}"), |(_, t)| (*t).to_owned());
        let text = render(
            &format!("{task} {{הציג|הציגה}} {{שם}} תפקוד {band} ({name} {value})."),
            ctx,
            values,
        );
        let item = BankItem {
            key: key.clone(),
            title: format!("{name} ({value})"),
            options: vec![BankOption {
                key: "add".to_owned(),
                label: ADD.to_owned(),
                text,
            }],
        };
        if VERBAL_TASKS.contains(&key.as_str()) {
            verbal.push(item);
        } else {
            performance.push(item);
        }
    }
    let group = |key: &str, title: &str, items: Vec<BankItem>| BankGroup {
        key: key.to_owned(),
        section: "cognitive".to_owned(),
        title: title.to_owned(),
        hint: "המשפטים נבנים מהציונים שבטבלה. אחרי כל אחד כדאי להוסיף \"במטלה זו...\" עם מה שראית."
            .to_owned(),
        items,
        join: BankJoin::Sentences,
        lead: String::new(),
        tail: TASK_MARK.to_owned(),
    };
    let mut out = Vec::new();
    if !verbal.is_empty() {
        out.push(group("tasks_verbal", "משפטי המטלות: התחום המילולי", verbal));
    }
    if !performance.is_empty() {
        out.push(group(
            "tasks_performance",
            "משפטי המטלות: התחום הביצועי",
            performance,
        ));
    }
    out
}

/// Every group of the bank, worded for the case: the fixed ones, and those built from its
/// score sheets. In the sections' order.
#[must_use]
pub fn bank_groups(ctx: &BankContext<'_>) -> Vec<BankGroup> {
    let values = ctx.values();
    let mut out = Vec::new();
    let mut tasks = Some(task_groups(ctx, &values));
    for g in GROUPS {
        // The task sentences come right after the openers of the two sides.
        if g.key == "score_meaning" {
            out.extend(tasks.take().unwrap_or_default());
        }
        let mut group = view(g, ctx, &values);
        if g.key == "ados_result" {
            keep_ados_direction(&mut group, ctx.sheets);
        }
        out.push(group);
    }
    out
}

/// With the total and the cut-off both in the table, only the result that agrees with them
/// is offered: "below the cut-off" is never written beside a total that reaches it.
fn keep_ados_direction(group: &mut BankGroup, sheets: &[ScoreSheet]) {
    let Some(sheet) = sheets.iter().find(|s| s.instrument == "ados_2") else {
        return;
    };
    let total = sheet_value(std::slice::from_ref(sheet), &["ados_2"], "total")
        .and_then(|(v, _)| v.parse::<f64>().ok());
    let (Some(total), Some(cutoff)) = (total, sheet.cutoff) else {
        return;
    };
    let wrong = if total >= cutoff {
        "negative"
    } else {
        "positive"
    };
    for item in &mut group.items {
        if item.key == "result" {
            item.options.retain(|o| !o.key.starts_with(wrong));
        }
    }
}

/// The paragraphs her choices make in `section`, in the bank's order whatever order she picked
/// them in. A group, a decision or an ending the bank does not hold (for this case), a choice
/// of another section, or a decision chosen twice, is an error and nothing is made.
pub fn bank_paragraphs(
    groups: &[BankGroup],
    section: &str,
    choices: &[BankChoice],
) -> Result<Vec<String>, String> {
    for (n, c) in choices.iter().enumerate() {
        let known = groups
            .iter()
            .find(|g| g.key == c.group && g.section == section)
            .and_then(|g| g.items.iter().find(|i| i.key == c.item))
            .is_some_and(|i| i.options.iter().any(|o| o.key == c.option));
        if !known {
            return Err(format!(
                "unknown choice {}/{}/{}",
                c.group, c.item, c.option
            ));
        }
        if choices
            .iter()
            .take(n)
            .any(|x| x.group == c.group && x.item == c.item)
        {
            return Err(format!("{}/{} chosen twice", c.group, c.item));
        }
    }
    let mut out = Vec::new();
    for g in groups.iter().filter(|g| g.section == section) {
        let chosen: Vec<&str> = g
            .items
            .iter()
            .filter_map(|i| {
                let c = choices
                    .iter()
                    .find(|c| c.group == g.key && c.item == i.key)?;
                let o = i.options.iter().find(|o| o.key == c.option)?;
                Some(o.text.as_str())
            })
            .collect();
        if chosen.is_empty() {
            continue;
        }
        match g.join {
            BankJoin::Each => out.extend(chosen.iter().map(|t| (*t).to_owned())),
            BankJoin::Sentences => {
                let mut text = chosen.join(" ");
                if !g.lead.is_empty() {
                    text = format!("{} {text}", g.lead);
                }
                if !g.tail.is_empty() {
                    text = format!("{text} {}", g.tail);
                }
                out.push(text);
            }
            BankJoin::Lines => {
                let mut lines: Vec<&str> = Vec::new();
                if !g.lead.is_empty() {
                    lines.push(&g.lead);
                }
                lines.extend(chosen);
                if !g.tail.is_empty() {
                    lines.push(&g.tail);
                }
                out.push(lines.join("\n"));
            }
        }
    }
    Ok(out)
}

/// The fixed sentences of the bank, without what a case fills in: every wording, both
/// genders, cut at the places a case's own words go. A paragraph made of these is her
/// recurring wording, not a paragraph copied from another child's report (D-227).
#[must_use]
pub fn bank_fixed_texts() -> Vec<String> {
    let mut out = Vec::new();
    for gender in [GrammaticalGender::Male, GrammaticalGender::Female] {
        let ctx = BankContext {
            gender: Some(gender),
            name: Some("\u{1}"),
            age: None,
            sheets: &[],
        };
        let values = BTreeMap::new();
        for g in GROUPS {
            let texts = g
                .items
                .iter()
                .flat_map(|i| i.options.iter().map(|o| o.text))
                .chain([g.lead, g.tail]);
            for t in texts.filter(|t| !t.is_empty()) {
                let text = render(t, &ctx, &values);
                if !out.contains(&text) {
                    out.push(text);
                }
            }
        }
        for (_, t) in TASKS {
            let text = render(t, &ctx, &values);
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// The sections the bank writes into.
#[must_use]
pub fn bank_sections() -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for g in GROUPS {
        if !out.contains(&g.section) {
            out.push(g.section);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scores::ScoreEntry;

    fn choice(group: &str, item: &str, option: &str) -> BankChoice {
        BankChoice {
            group: group.to_owned(),
            item: item.to_owned(),
            option: option.to_owned(),
        }
    }

    fn sheet(instrument: &str, entries: &[(&str, f64)]) -> ScoreSheet {
        ScoreSheet {
            instrument: instrument.to_owned(),
            module: "3".to_owned(),
            cutoff: Some(7.0),
            entries: entries
                .iter()
                .map(|(m, v)| ScoreEntry {
                    measure: (*m).to_owned(),
                    value: *v,
                    note: String::new(),
                })
                .collect(),
            notes: String::new(),
            basis: None,
            rater: None,
            validity: None,
        }
    }

    fn ctx<'a>(gender: GrammaticalGender, sheets: &'a [ScoreSheet]) -> BankContext<'a> {
        BankContext {
            gender: Some(gender),
            name: Some("נועם"),
            age: Some("5 שנים ו-4 חודשים".to_owned()),
            sheets,
        }
    }

    fn option<'a>(groups: &'a [BankGroup], group: &str, item: &str, option: &str) -> &'a str {
        groups
            .iter()
            .find(|g| g.key == group)
            .and_then(|g| g.items.iter().find(|i| i.key == item))
            .and_then(|i| i.options.iter().find(|o| o.key == option))
            .map(|o| o.text.as_str())
            .unwrap_or_default()
    }

    #[test]
    fn a_girl_is_worded_in_the_feminine_to_the_end_of_the_phrase() {
        let groups = bank_groups(&ctx(GrammaticalGender::Female, &[]));
        let text = option(&groups, "emotional_frame", "trigger", "distress");
        assert!(text.contains("חשה בטוחה ונינוחה"), "{text}");
    }

    #[test]
    fn with_no_name_the_article_folds_into_the_prefix() {
        let groups = bank_groups(&BankContext::default());
        let text = option(&groups, "recommendations", "therapy", "weekly");
        assert!(text.contains("שבועי לילד והדרכת"), "{text}");
        let all: String = groups
            .iter()
            .flat_map(|g| &g.items)
            .flat_map(|i| &i.options)
            .map(|o| o.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for wrong in ["להילד", "בהילד", "כהילד"] {
            assert!(!all.contains(wrong), "{wrong}");
        }
    }

    #[test]
    fn a_sheet_the_staff_filled_is_never_worded_as_the_parents() {
        let mut staff = sheet("asrs", &[("total", 71.0)]);
        staff.rater = Some(crate::scores::Rater::Teacher);
        let sheets = [staff];
        let groups = bank_groups(&ctx(GrammaticalGender::Male, &sheets));
        let text = option(&groups, "screening", "result", "above");
        assert!(text.contains("[חסר:"), "{text}");
        assert!(!text.contains("71"), "{text}");
    }

    #[test]
    fn only_the_ados_result_that_agrees_with_the_table_is_offered() {
        let sheets = [sheet("ados_2", &[("total", 9.0)])];
        let groups = bank_groups(&ctx(GrammaticalGender::Male, &sheets));
        assert!(!option(&groups, "ados_result", "result", "positive_number").is_empty());
        assert!(option(&groups, "ados_result", "result", "negative_number").is_empty());
        assert!(option(&groups, "ados_result", "result", "negative").is_empty());
        let sheets = [sheet("ados_2", &[("total", 4.0)])];
        let groups = bank_groups(&ctx(GrammaticalGender::Male, &sheets));
        assert!(option(&groups, "ados_result", "result", "positive").is_empty());
        assert!(!option(&groups, "ados_result", "result", "negative").is_empty());
    }

    #[test]
    fn keys_are_unique_and_every_decision_has_an_ending() {
        let groups = bank_groups(&BankContext::default());
        let mut keys: Vec<&str> = groups.iter().map(|g| g.key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), groups.len());
        for g in &groups {
            assert!(!g.items.is_empty(), "{}", g.key);
            let mut items: Vec<&str> = g.items.iter().map(|i| i.key.as_str()).collect();
            items.sort_unstable();
            items.dedup();
            assert_eq!(items.len(), g.items.len(), "{}", g.key);
            for i in &g.items {
                assert!(!i.options.is_empty(), "{}/{}", g.key, i.key);
                let mut opts: Vec<&str> = i.options.iter().map(|o| o.key.as_str()).collect();
                opts.sort_unstable();
                opts.dedup();
                assert_eq!(opts.len(), i.options.len(), "{}/{}", g.key, i.key);
            }
        }
    }

    #[test]
    fn no_wording_is_left_with_a_brace_and_every_marker_closes() {
        for gender in [GrammaticalGender::Male, GrammaticalGender::Female] {
            for g in bank_groups(&ctx(gender, &[])) {
                for o in g.items.iter().flat_map(|i| &i.options) {
                    assert!(!o.text.contains(['{', '}', '|']), "{}", o.text);
                    assert_eq!(
                        o.text.matches("[חסר: ").count(),
                        o.text.matches(']').count(),
                        "{}",
                        o.text
                    );
                }
                assert!(!g.lead.contains(['{', '}']), "{}", g.lead);
            }
        }
    }

    #[test]
    fn the_wording_follows_the_childs_gender_name_and_age() {
        let male = bank_groups(&ctx(GrammaticalGender::Male, &[]));
        let p = bank_paragraphs(
            &male,
            "referral",
            &[
                choice("referral_opening", "parents_ask", "understand"),
                choice("referral_opening", "who_referred", "parents"),
            ],
        )
        .unwrap();
        assert_eq!(p.len(), 1);
        assert!(
            p[0].starts_with("נועם, בן 5 שנים ו-4 חודשים בעת האבחון, הופנה לאבחון ביוזמת הוריו")
        );
        assert!(p[0].ends_with("ההורים מבקשים להעמיק את ההבנה סביב קשיים אלו."));
        let female = bank_groups(&ctx(GrammaticalGender::Female, &[]));
        let p = bank_paragraphs(
            &female,
            "referral",
            &[choice("referral_opening", "who_referred", "parents")],
        )
        .unwrap();
        assert!(
            p[0].starts_with("נועם, בת 5 שנים ו-4 חודשים בעת האבחון, הופנתה לאבחון ביוזמת הוריה")
        );
        // No name in the case: the plain word.
        let anon = bank_groups(&BankContext::default());
        let p = bank_paragraphs(
            &anon,
            "referral",
            &[choice("referral_opening", "who_referred", "parents")],
        )
        .unwrap();
        assert!(p[0].starts_with("הילד, בן [חסר: הגיל] בעת האבחון"));
    }

    #[test]
    fn the_dsm_frame_is_written_for_both_outcomes_under_its_headings() {
        let groups = bank_groups(&ctx(GrammaticalGender::Male, &[]));
        let met = bank_paragraphs(
            &groups,
            "dsm",
            &[
                choice("dsm_opening", "opening", "met_short"),
                choice("dsm_a", "reciprocity", "met"),
                choice("dsm_a", "nonverbal", "met"),
                choice("dsm_a", "relationships", "met"),
                choice("dsm_b", "interests", "met"),
                choice("dsm_b", "sensory", "met"),
                choice("dsm_rest", "early_and_function", "met"),
                choice("dsm_rest", "not_better_explained", "met"),
                choice("dsm_rest", "closing", "asd"),
            ],
        )
        .unwrap();
        assert_eq!(met.len(), 4);
        assert!(met[0].contains("נועם עונה על הקריטריונים"));
        assert!(met[1].starts_with("1. לקות עקבית ומתמשכת"));
        assert_eq!(met[1].lines().count(), 4);
        assert!(met[2].contains("[חסר: תחום העניין]"));
        assert!(met[3].contains("בילדות המוקדמת"));
        assert!(met[3].ends_with("ברצף האוטיזם (ASD)."));
        let not = bank_paragraphs(
            &groups,
            "dsm",
            &[
                choice("dsm_opening", "opening", "not_met"),
                choice("dsm_a", "reciprocity", "not_met"),
                choice("dsm_rest", "early_and_function", "not_relevant"),
                choice("dsm_rest", "closing", "not_asd_secondary"),
            ],
        )
        .unwrap();
        assert!(not[0].contains("נועם אינו עונה על הקריטריונים"));
        assert!(not[1].contains("ללא קושי בקיום מעגלי שיח שוטפים"));
        assert!(not[2].contains("קיימים קשיי תקשורת משניים"));
        // What she set as the outcome and what these say agree (D-221).
        assert!(crate::check_dsm_outcome(&met[0], Some(crate::DsmOutcome::Met)).is_empty());
        assert!(crate::check_dsm_outcome(&not[0], Some(crate::DsmOutcome::NotMet)).is_empty());
        assert!(!crate::check_dsm_outcome(&not[0], Some(crate::DsmOutcome::Met)).is_empty());
    }

    #[test]
    fn recommendations_are_a_paragraph_each_in_her_fixed_order() {
        let groups = bank_groups(&ctx(GrammaticalGender::Female, &[]));
        let p = bank_paragraphs(
            &groups,
            "recommendations",
            &[
                choice("recommendations", "insurance", "add"),
                choice("recommendations", "therapy", "dyadic"),
                choice("recommendations", "setting", "either"),
            ],
        )
        .unwrap();
        assert_eq!(p.len(), 3);
        assert!(p[0].contains("התואמת את צרכיה או לחילופין"));
        assert!(p[1].starts_with("טיפול פסיכולוגי דיאדי לנועם"));
        assert!(p[2].contains("ביטוח לאומי"));
    }

    #[test]
    fn scores_and_ranges_come_from_the_cases_sheets() {
        let sheets = [
            sheet(
                "wppsi_iii",
                &[
                    ("viq", 112.0),
                    ("piq", 88.0),
                    ("information", 13.0),
                    ("comprehension", 9.0),
                    ("block_design", 6.0),
                    ("symbol_search", 10.0),
                ],
            ),
            sheet("ados_2", &[("total", 11.0)]),
            sheet(
                "abas_2",
                &[
                    ("gac", 84.0),
                    ("conceptual", 90.0),
                    ("social", 75.0),
                    ("practical", 88.0),
                ],
            ),
        ];
        let c = ctx(GrammaticalGender::Male, &sheets);
        let groups = bank_groups(&c);
        let verbal = groups.iter().find(|g| g.key == "tasks_verbal").unwrap();
        assert_eq!(verbal.items.len(), 2);
        let performance = groups
            .iter()
            .find(|g| g.key == "tasks_performance")
            .unwrap();
        assert_eq!(performance.items.len(), 2);
        let p = bank_paragraphs(
            &groups,
            "cognitive",
            &[
                choice("tasks_verbal", "information", "add"),
                choice("tasks_verbal", "comprehension", "add"),
                choice("tasks_performance", "block_design", "add"),
                choice("tasks_performance", "symbol_search", "add"),
                choice("score_meaning", "overall", "gap"),
            ],
        )
        .unwrap();
        assert_eq!(p.len(), 3);
        assert!(
            p[0].contains("הציג נועם תפקוד ממוצע גבוה (מידע 13)"),
            "{}",
            p[0]
        );
        assert!(p[0].contains("תפקוד ממוצע (הבנה 9)"), "{}", p[0]);
        assert!(p[0].ends_with(TASK_MARK));
        assert!(p[1].contains("תפקוד ממוצע נמוך (קוביות 6)"), "{}", p[1]);
        assert!(p[1].contains("בתת-המבחן חיפוש סמלים הציג נועם תפקוד ממוצע (חיפוש סמלים 10)"));
        assert!(p[2].contains("בטווח: ממוצע גבוה (VIQ 112)"), "{}", p[2]);
        assert!(p[2].contains("בטווח: ממוצע נמוך (PIQ 88)"), "{}", p[2]);
        // Each of these is the table's number and range: the score check has nothing to say.
        for text in &p {
            assert_eq!(
                crate::check_scores(text, &sheets),
                Vec::<String>::new(),
                "{text}"
            );
        }
        let ados = bank_paragraphs(
            &groups,
            "communication",
            &[choice("ados_result", "result", "positive_number")],
        )
        .unwrap();
        assert!(
            ados[0].contains("הינו 11, כאשר נקודת החתך היא 7."),
            "{}",
            ados[0]
        );
        assert_eq!(crate::check_scores(&ados[0], &sheets), Vec::<String>::new());
        let abas =
            bank_paragraphs(&groups, "adaptive", &[choice("abas", "result", "add")]).unwrap();
        assert!(abas[0].contains("ABAS-II"));
        assert!(abas[0].contains("(GAC=84)"));
        assert!(!abas[0].contains("[חסר"), "{}", abas[0]);
        assert_eq!(crate::check_scores(&abas[0], &sheets), Vec::<String>::new());
    }

    #[test]
    fn a_case_without_sheets_has_no_task_sentences_and_leaves_markers() {
        let groups = bank_groups(&BankContext::default());
        assert!(!groups.iter().any(|g| g.key.starts_with("tasks_")));
        let p = bank_paragraphs(&groups, "adaptive", &[choice("abas", "result", "add")]).unwrap();
        assert!(p[0].contains("[חסר: הציון הכללי]"));
        assert!(p[0].contains("[חסר: שם הכלי]"));
    }

    #[test]
    fn an_unknown_misplaced_or_repeated_choice_makes_nothing() {
        let groups = bank_groups(&BankContext::default());
        assert!(bank_paragraphs(&groups, "dsm", &[choice("dsm_a", "nope", "met")]).is_err());
        assert!(bank_paragraphs(&groups, "dsm", &[choice("nope", "x", "y")]).is_err());
        // A choice of another section.
        assert!(
            bank_paragraphs(&groups, "summary", &[choice("dsm_a", "reciprocity", "met")]).is_err()
        );
        assert!(bank_paragraphs(
            &groups,
            "dsm",
            &[
                choice("dsm_a", "reciprocity", "met"),
                choice("dsm_a", "reciprocity", "not_met")
            ]
        )
        .is_err());
        assert!(bank_paragraphs(&groups, "dsm", &[]).unwrap().is_empty());
    }

    /// The typing mistakes her reports hand down from one to the next are not in the bank.
    #[test]
    fn the_inherited_typing_mistakes_are_not_in_the_bank() {
        for t in bank_fixed_texts() {
            for wrong in ["המקודמת", "addition", "Wippsi", "ציון ככלי", "DSM-V"] {
                assert!(!t.contains(wrong), "{t}");
            }
        }
    }

    /// The browser preview reads the same bank (apps/desktop/src/web/phraseBank.json).
    #[test]
    fn the_browser_preview_uses_this_bank() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/desktop/src/web/phraseBank.json"
        );
        let committed: Vec<BankGroup> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default())
                .unwrap_or_default();
        let ours = bank_groups(&BankContext::default());
        assert_eq!(
            committed, ours,
            "run: cargo run -p dv-domain --example bank_json -- apps/desktop/src/web/phraseBank.json"
        );
    }
}
