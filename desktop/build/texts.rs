//! Writes a function for each text in the folder `i18n`, which has them the way Android does: see
//! `docs/i18n.md`. What is wrong with a text stops the build here, before anyone reads it.

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs, mem,
    path::Path,
};

use roxmltree::{Document, Node};

/// The folders the desktop app has its texts from: those both apps have, and its own.
const FOLDERS: [&str; 2] = ["../i18n/common", "../i18n/desktop"];
/// The forms a text can have, besides the one for all other counts.
const QUANTITIES: [&str; 5] = ["zero", "one", "two", "few", "many"];
/// What the values that go into a text are called in its function, by their numbers.
const VALUES: [&str; 3] = ["first", "second", "third"];

/// The texts of one language by their names.
type Texts = BTreeMap<String, Text>;

struct Text {
    /// What it says for all counts that `forms` has nothing for.
    other: String,
    forms: Vec<(&'static str, String)>,
    /// Whether it depends on a count.
    counted: bool,
    /// Whether it is the same in every language.
    fixed: bool,
}

/// A part of a text.
enum Part {
    Words(String),
    /// The value with this number, and whether it is a whole number.
    Value(usize, bool),
}

pub fn write() {
    let mut languages = BTreeSet::new();
    for folder in FOLDERS {
        println!("cargo::rerun-if-changed={folder}");
        let entries = fs::read_dir(folder).unwrap_or_else(|error| panic!("{folder}: {error}"));
        for entry in entries {
            let name = entry.unwrap().file_name().into_string().unwrap();
            languages.extend(name.strip_prefix("values-").map(str::to_owned));
        }
    }
    let english = read("values");
    let others: Vec<(String, Texts)> = languages
        .iter()
        .map(|language| (code(language), read(&format!("values-{language}"))))
        .collect();

    // English is first: what another language has no text for is shown in it.
    let mut codes = vec!["en"];
    codes.extend(others.iter().map(|(code, _)| code.as_str()));
    let mut functions = format!(
        "/// The codes of the languages there are texts in.\n\
         pub const LANGUAGES: [&str; {}] = {codes:?};\n",
        codes.len()
    );
    for (code, texts) in &others {
        check(code, texts, &english);
    }
    for (name, text) in &english {
        let translated = others.iter().enumerate();
        let translated = translated
            .filter_map(|(index, (code, texts))| Some((index + 1, code, texts.get(name)?)))
            .collect();
        functions += &function(name, text, translated);
    }
    let folder = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&folder).join("texts.rs"), functions).unwrap();
}

/// The code of a language, such as "pt-BR", from how Android names its folder: "pt-rBR", or
/// "b+sr+Latn" where it isn't a region that follows.
fn code(folder: &str) -> String {
    match folder.strip_prefix("b+") {
        Some(parts) => parts.replace('+', "-"),
        None => folder.replace("-r", "-"),
    }
}

/// The texts in `values` of every folder.
fn read(values: &str) -> Texts {
    let mut texts = Texts::new();
    for folder in FOLDERS {
        let path = format!("{folder}/{values}/strings.xml");
        // Another language can have texts in one of them only.
        if values != "values" && !Path::new(&path).exists() {
            continue;
        }
        let file = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let xml = Document::parse(&file).unwrap_or_else(|error| panic!("{path}: {error}"));
        for node in xml.root_element().children().filter(Node::is_element) {
            let name = node.attribute("name").unwrap_or_default();
            let place = format!("{path}: {name}");
            let known = texts.insert(name.to_owned(), text(node, &place));
            assert!(known.is_none(), "{place} is there twice");
        }
    }
    texts
}

fn text(node: Node, place: &str) -> Text {
    let counted = match node.tag_name().name() {
        "string" => false,
        "plurals" => true,
        tag => panic!("{place}: the desktop app can't read <{tag}>"),
    };
    let form = |quantity: &str| {
        let mut items = node.children().filter(Node::is_element);
        let item = items.find(|item| item.attribute("quantity") == Some(quantity))?;
        Some(unescape(item, place))
    };
    let other = if counted {
        form("other").unwrap_or_else(|| panic!("{place} has nothing for \"other\""))
    } else {
        unescape(node, place)
    };
    let forms = QUANTITIES.into_iter().filter(|_| counted);
    Text {
        forms: forms
            .filter_map(|quantity| Some((quantity, form(quantity)?)))
            .filter(|(_, text)| *text != other)
            .collect(),
        other,
        counted,
        fixed: node.attribute("translatable") == Some("false"),
    }
}

/// The text of `node`, without what Android needs before some letters.
fn unescape(node: Node, place: &str) -> String {
    let is_text = node.children().all(|child| !child.is_element());
    assert!(
        is_text,
        "{place}: the desktop app can't read tags in a text"
    );
    let mut text = String::new();
    let mut letters = node.text().unwrap_or_default().chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n') => text.push('\n'),
                Some(letter @ ('\'' | '"' | '\\' | '@' | '?')) => text.push(letter),
                _ => panic!("{place}: the desktop app can't read what follows a \\"),
            },
            '\'' | '"' => panic!("{place}: Android needs a \\ before {letter}"),
            letter => text.push(letter),
        }
    }
    let is_plain = !text.is_empty() && text.trim() == text && !text.contains("  ");
    assert!(
        is_plain,
        "{place} is empty, or has spaces that Android leaves out"
    );
    text
}

/// The words and the values of `text`. Without values it is shown as it is, as on Android.
fn parts(text: &str, place: &str) -> Vec<Part> {
    if !text.contains('$') {
        return vec![Part::Words(text.to_owned())];
    }
    let mut parts = vec![];
    let mut words = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        words += &rest[..at];
        rest = &rest[at + 1..];
        match rest.as_bytes() {
            [b'%', ..] => {
                words.push('%');
                rest = &rest[1..];
            }
            [number @ b'1'..=b'3', b'$', kind @ (b's' | b'd'), ..] => {
                let value = Part::Value((number - b'1') as usize, *kind == b'd');
                parts.extend([Part::Words(mem::take(&mut words)), value]);
                rest = &rest[3..];
            }
            _ => panic!("{place}: a value is written as %1$s or %1$d, and a percent sign as %%"),
        }
    }
    parts.push(Part::Words(words + rest));
    parts
}

/// The values that go into `text`, by their numbers, each with whether it is a whole number.
fn values(text: &str, place: &str) -> BTreeSet<(usize, bool)> {
    let parts = parts(text, place).into_iter();
    let values = parts.filter_map(|part| match part {
        Part::Value(number, whole) => Some((number, whole)),
        Part::Words(_) => None,
    });
    values.collect()
}

/// Stops the build where the `texts` of a language don't fit the `english` ones, and says which it
/// doesn't have.
fn check(code: &str, texts: &Texts, english: &Texts) {
    for (name, text) in texts {
        let place = format!("{name} in {code}");
        let Some(source) = english.get(name) else {
            panic!("{place} isn't there in English");
        };
        assert!(
            text.counted == source.counted,
            "{place} is of another kind than in English"
        );
        let all = values(&source.other, name);
        // The text for a single one can do without the number.
        let fits = values(&text.other, &place) == all
            && text
                .forms
                .iter()
                .all(|(_, form)| values(form, &place).is_subset(&all));
        assert!(fits, "{place} has other values than in English");
    }
    let missing = english
        .iter()
        .filter(|(name, text)| !text.fixed && !texts.contains_key(*name));
    let missing: Vec<&str> = missing.map(|(name, _)| name.as_str()).collect();
    if !missing.is_empty() {
        println!(
            "cargo::warning=not translated into {code}: {}",
            missing.join(", ")
        );
    }
}

/// The function that gives the text called `name`. Those `translated` come with the places of their
/// languages and their codes.
fn function(name: &str, english: &Text, translated: Vec<(usize, &String, &Text)>) -> String {
    let values = values(&english.other, name);
    // How many there are is the first value of a counted text, unless it comes written out.
    let is_count = |number: usize, whole: bool| english.counted && number == 0 && whole;
    let show = |text: &str| {
        if values.is_empty() {
            return format!("{text:?}");
        }
        let mut words = String::new();
        for part in parts(text, name) {
            match part {
                Part::Words(text) => words += &text.replace('{', "{{").replace('}', "}}"),
                Part::Value(number, whole) if is_count(number, whole) => words += "{count}",
                Part::Value(number, _) => write!(words, "{{{}}}", VALUES[number]).unwrap(),
            }
        }
        if words.contains('{') {
            format!("format!({words:?})")
        } else {
            format!("{text:?}.to_owned()")
        }
    };
    let say = |language: &str, text: &Text| {
        let other = show(&text.other);
        if text.forms.is_empty() {
            return other;
        }
        let forms = text.forms.iter().map(|(quantity, form)| {
            let first = quantity[..1].to_uppercase();
            format!("Plural::{first}{} => {}, ", &quantity[1..], show(form))
        });
        let forms: String = forms.collect();
        format!("match plural({language:?}, count) {{ {forms}_ => {other} }}")
    };
    let mut body = say("en", english);
    if !translated.is_empty() {
        let languages = translated
            .iter()
            .map(|(place, language, text)| format!("{place} => {}, ", say(language, text)));
        let languages: String = languages.collect();
        body = format!("match place() {{ {languages}_ => {body} }}");
    }
    let mut given: Vec<String> = values
        .iter()
        .filter(|(number, whole)| !is_count(*number, *whole))
        .map(|(number, _)| format!("{}: impl std::fmt::Display", VALUES[*number]))
        .collect();
    if english.counted {
        given.insert(0, "count: u64".to_owned());
    }
    let given = given.join(", ");
    let result = if values.is_empty() {
        "&'static str"
    } else {
        "String"
    };
    let about = english.other.replace('\n', " ");
    format!("\n/// {about}\npub fn {name}({given}) -> {result} {{\n    {body}\n}}\n")
}
