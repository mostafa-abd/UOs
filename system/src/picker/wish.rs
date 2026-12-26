//! What an app asks for, as org.freedesktop.impl.portal.FileChooser describes it. The texts come
//! from any app, so they are cut, and what makes no sense is left out.

use crate::attributes;
use crate::bus::{Data, Message};
use crate::defaults;
use crate::files::page_path;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Where the file is that a path of the portal for documents stands for.
const REAL: &str = "user.document-portal.host-path";
const MOST: usize = 200;
/// Patterns of names in one filter. "Any picture" has about 200.
const MOST_PATTERNS: usize = 4000;

#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum Kind {
    #[default]
    Open,
    Save,
    SaveMany,
}

/// Patterns with a 0 are names such as "*.png", with a 1 they are types such as "image/png".
#[derive(Debug, PartialEq, Clone)]
pub struct Filter {
    pub name: String,
    pub patterns: Vec<(u32, String)>,
}

/// A list to choose from, or a box to tick when it has no options.
#[derive(Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    label: String,
    options: Vec<(String, String)>,
    value: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Wish {
    pub kind: Kind,
    /// Where the app can take the question back.
    pub handle: String,
    pub app: String,
    title: String,
    go: String,
    pub many: bool,
    pub folders: bool,
    pub filters: Vec<Filter>,
    /// The filter that is chosen at the beginning.
    pub filter: Option<usize>,
    pub choices: Vec<Choice>,
    folder: Option<PathBuf>,
    name: String,
    /// Several new files in one folder.
    pub names: Vec<String>,
}

fn short(text: &str, most: usize) -> String {
    text.chars().filter(|letter| !letter.is_control()).take(most).collect()
}

fn text(data: Option<&Data>, most: usize) -> String {
    short(data.and_then(Data::text).unwrap_or_default(), most)
}

/// "_Open" marks the letter for a key, and "__" is a real line.
fn label(text: &str) -> String {
    text.replace("__", "\0").replace('_', "").replace('\0', "_")
}

/// A path is a row of bytes with a zero at its end.
fn path(data: Option<&Data>) -> Option<PathBuf> {
    let Data::Bytes(bytes) = data? else { return None };
    let bytes = bytes.split(|byte| *byte == 0).next()?;
    let path = Path::new(OsStr::from_bytes(bytes));
    if !path.is_absolute() {
        return None;
    }
    // An app in a sandbox knows its files under other names.
    Some(attributes::read(path, REAL).map(|real| PathBuf::from(real.trim_end_matches('\0'))).filter(|real| real.is_absolute()).unwrap_or_else(|| path.to_owned()))
}

fn filter(data: &Data) -> Option<Filter> {
    let [name, patterns] = data.list() else { return None };
    let pattern = |data: &Data| match data.list() {
        [Data::Number(kind @ (0 | 1)), pattern] => Some((*kind as u32, short(pattern.text()?, 200))),
        _ => None,
    };
    // The name goes back as it came, because the app looks for it.
    Some(Filter { name: name.text()?.chars().take(500).collect(), patterns: patterns.list().iter().take(MOST).filter_map(pattern).collect() })
}

impl Filter {
    /// Patterns of names for all of it, and whether names without any end fit too.
    fn view(&self) -> Value {
        let types: Vec<&str> = self.patterns.iter().filter(|(kind, _)| *kind == 1).map(|(_, kind)| kind.as_str()).collect();
        let mut names: Vec<String> = self.patterns.iter().filter(|(kind, _)| *kind == 0).map(|(_, name)| name.clone()).collect();
        let own = names.len();
        let mut is_text = false;
        if !types.is_empty() {
            let (known, plain) = defaults::names_of(&types);
            names.extend(known);
            is_text = plain;
        }
        names.truncate(MOST_PATTERNS);
        json!({ "name": short(&self.name, 200), "names": names, "own": own, "plain": is_text })
    }
}

impl Choice {
    fn read(data: &Data) -> Option<Self> {
        let [id, name, options, value] = data.list() else { return None };
        let option = |data: &Data| match data.list() {
            [id, name] => Some((id.text()?.to_owned(), short(name.text()?, 200))),
            _ => None,
        };
        let choice = Choice {
            id: id.text().filter(|id| id.len() < 300)?.to_owned(),
            label: short(name.text()?, 200),
            options: options.list().iter().take(MOST).filter_map(option).collect(),
            value: value.text()?.to_owned(),
        };
        // Without a start value the first one counts.
        let value = choice.answer(Some(&choice.value));
        Some(Choice { value, ..choice })
    }

    /// Only an answer that there is.
    pub fn answer(&self, said: Option<&str>) -> String {
        let said = said.unwrap_or(&self.value);
        if self.options.is_empty() {
            return if said == "true" { "true" } else { "false" }.into();
        }
        let has = |value: &str| self.options.iter().any(|(id, _)| id == value);
        if has(said) { said } else if has(&self.value) { &self.value } else { &self.options[0].0 }.to_owned()
    }
}

impl Wish {
    /// Reads a call: (handle, app, window, title, options). The window is the one of the app, and the
    /// shell comes in front of all of them.
    pub fn read(message: &Message) -> Option<Self> {
        let kind = match message.member.as_str() {
            "OpenFile" => Kind::Open,
            "SaveFile" => Kind::Save,
            "SaveFiles" => Kind::SaveMany,
            _ => return None,
        };
        let [handle, app, _, title, options] = message.body.as_slice() else { return None };
        let is_on = |key: &str| options.get(key).and_then(Data::number) == Some(1);
        let list = |key: &str| options.get(key).map(Data::list).unwrap_or_default().iter().take(MOST);

        let mut filters: Vec<Filter> = list("filters").filter_map(filter).collect();
        let current = options.get("current_filter").and_then(filter);
        let at = current.as_ref().and_then(|current| filters.iter().position(|other| other == current).or_else(|| filters.iter().position(|other| other.name == current.name)));
        if let (Some(current), true) = (current, filters.is_empty()) {
            filters.push(current);
        }
        let filter = (!filters.is_empty()).then(|| at.unwrap_or(0));

        // A file that is saved again brings its folder and its name.
        let file = path(options.get("current_file")).filter(|_| kind == Kind::Save);
        let name = file.as_ref().and_then(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned());
        let folder = file.as_ref().and_then(|file| file.parent()).map(Path::to_owned).or_else(|| path(options.get("current_folder")));
        let bytes = |data: &Data| match data {
            Data::Bytes(bytes) => Path::new(OsStr::from_bytes(bytes.split(|byte| *byte == 0).next()?)).file_name()?.to_str().map(str::to_owned),
            _ => None,
        };
        Some(Wish {
            kind,
            handle: handle.text()?.to_owned(),
            app: app.text()?.to_owned(),
            title: text(Some(title), 200),
            go: label(&text(options.get("accept_label"), 60)),
            many: kind == Kind::Open && is_on("multiple"),
            folders: kind == Kind::Open && is_on("directory"),
            filters,
            filter,
            choices: list("choices").take(30).filter_map(Choice::read).collect(),
            folder,
            name: name.unwrap_or_else(|| text(options.get("current_name"), 250).replace('/', "-")),
            names: list("files").filter_map(bytes).collect(),
        })
        .filter(|wish| kind != Kind::SaveMany || !wish.names.is_empty())
    }

    /// For the page. The folder is one that it can open, or null.
    pub fn view(&self) -> Value {
        let choice = |choice: &Choice| json!({ "id": choice.id, "label": choice.label, "options": choice.options, "value": choice.value });
        let folder = self.folder.as_ref().and_then(|folder| folder.ancestors().find(|folder| folder.is_dir())).and_then(page_path);
        json!({
            "do": match self.kind { Kind::Open => "open", Kind::Save => "save", Kind::SaveMany => "save-many" },
            "title": self.title, "go": self.go, "many": self.many, "folders": self.folders, "folder": folder, "name": self.name, "count": self.names.len(),
            "kinds": self.filters.iter().map(Filter::view).collect::<Vec<_>>(), "kind": self.filter, "choices": self.choices.iter().map(choice).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Data {
        Data::Text(text.into())
    }

    fn list(list: Vec<Data>) -> Data {
        Data::List(list)
    }

    fn call(member: &str, options: Vec<(&str, Data)>) -> Message {
        let options = options.into_iter().map(|(key, value)| list(vec![text(key), value])).collect();
        let body = vec![text("/org/x/request/1"), text("org.x.App"), text("wayland:1"), text("Open\nit"), list(options)];
        Message { member: member.into(), body, ..Message::default() }
    }

    fn pattern(kind: i64, words: &str) -> Data {
        list(vec![Data::Number(kind), text(words)])
    }

    #[test]
    fn a_question_is_read_whole() {
        let pictures = || list(vec![text("Pictures"), list(vec![pattern(0, "*.[pP][nN][gG]"), pattern(7, "x")])]);
        let any = list(vec![text("All"), list(vec![pattern(0, "*")])]);
        let coding = list(vec![text("coding"), text("Coding"), list(vec![list(vec![text("a"), text("A")]), list(vec![text("b"), text("B")])]), text("")]);
        let bom = list(vec![text("bom"), text("Mark"), list(vec![]), text("true")]);
        let wish = Wish::read(&call("OpenFile", vec![
            ("accept_label", text("_Take__it")), ("multiple", Data::Number(1)), ("filters", list(vec![any, pictures()])),
            ("current_filter", pictures()), ("choices", list(vec![coding, bom, text("odd")])),
        ])).unwrap();
        assert_eq!((wish.title.as_str(), wish.go.as_str(), wish.many, wish.folders), ("Openit", "Take_it", true, false));
        assert_eq!((wish.filter, wish.filters[1].patterns.len(), wish.choices.len()), (Some(1), 1, 2));
        assert_eq!(wish.choices[0].answer(None), "a");
        assert_eq!((wish.choices[0].answer(Some("b")), wish.choices[0].answer(Some("c"))), ("b".into(), "a".into()));
        assert_eq!((wish.choices[1].answer(None), wish.choices[1].answer(Some("no"))), ("true".into(), "false".into()));
        assert_eq!(wish.view()["kinds"][1], json!({ "name": "Pictures", "names": ["*.[pP][nN][gG]"], "own": 1, "plain": false }));
    }

    #[test]
    fn a_file_that_is_saved_again_keeps_its_name() {
        let file = Data::Bytes(b"/tmp/not-there/Plan.txt\0".to_vec());
        let wish = Wish::read(&call("SaveFile", vec![("current_file", file), ("current_name", text("other")), ("multiple", Data::Number(1))])).unwrap();
        assert_eq!((wish.name.as_str(), wish.folder.as_deref(), wish.many), ("Plan.txt", Some(Path::new("/tmp/not-there")), false));
        let wish = Wish::read(&call("SaveFile", vec![("current_name", text("a/b")), ("current_folder", Data::Bytes(b"no path\0".to_vec()))])).unwrap();
        assert_eq!((wish.name.as_str(), wish.folder.as_ref()), ("a-b", None));
        // The app sees only names, also when it sends whole paths.
        let names = list(vec![Data::Bytes(b"a.txt\0".to_vec()), Data::Bytes(b"/etc/b.txt\0".to_vec()), text("odd")]);
        assert_eq!(Wish::read(&call("SaveFiles", vec![("files", names)])).unwrap().names, ["a.txt", "b.txt"]);
        assert!(Wish::read(&call("SaveFiles", vec![])).is_none() && Wish::read(&call("Other", vec![])).is_none());
        assert!(Wish::read(&Message { member: "OpenFile".into(), body: vec![text("/x")], ..Message::default() }).is_none());
    }
}
