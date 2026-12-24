//! `ae docs`: a Markdown page for every public type, made from the comments in the code.
//!
//! The compiler's own tool reads the code and writes JSON, and this makes pages of it. That
//! JSON is not a stable format, so everything here is read with care, and what is missing is
//! left out.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The version of the JSON that this was written for.
const FORMAT: u64 = 60;
/// A line in every page, so that only pages of this command are ever deleted.
const MARK: &str = "generated: true";

/// A package with a library.
struct Package {
    name: String,
    /// As it is written in code.
    krate: String,
    about: String,
    /// Its folder, seen from the workspace.
    folder: String,
    data: Value,
}

/// Where something is described: a page, and a heading on it.
#[derive(Clone)]
struct Spot {
    page: String,
    anchor: Option<String>,
}

/// How games write the path of a crate or a name.
#[derive(Default)]
struct Facade {
    /// `ae_scene` is `astra_engine_client::scene`.
    crates: HashMap<String, String>,
    /// Names of a prelude, and which one.
    preludes: HashMap<(String, String), String>,
}

struct Book {
    packages: Vec<Package>,
    /// Types and traits by crate and name.
    pages: HashMap<(String, String), Spot>,
    facade: Facade,
}

/// Writes the pages of a workspace into a folder, and says how many there are.
pub fn write(workspace: &Path, out: &Path) -> Result<String, String> {
    let mut book = Book {
        packages: read(workspace)?,
        pages: HashMap::new(),
        facade: Facade::default(),
    };
    book.find_facades();
    let mut public = Vec::new();
    for package in &book.packages {
        let items = package.public();
        for item in items.iter().filter(|i| i.has_page()) {
            let page = format!("{}/{}.md", package.name, slug(item.name));
            let spot = Spot { page, anchor: None };
            let key = (package.krate.clone(), item.name.to_owned());
            book.pages.insert(key, spot);
        }
        public.push(items);
    }
    let mut files = BTreeMap::new();
    for (package, items) in book.packages.iter().zip(&public) {
        let writer = Writer::new(&book, package, items);
        files.insert(format!("{}/index.md", package.name), writer.package(items));
        for item in items.iter().filter(|i| i.has_page()) {
            let page = format!("{}/{}.md", package.name, slug(item.name));
            files.insert(page, writer.item(item));
        }
    }
    files.insert("index.md".into(), book.index());

    clear(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (page, text) in &files {
        let path = out.join(page);
        let folder = path.parent().unwrap_or(out);
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&path, tidy(text)))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(format!("wrote {} pages to {}", files.len(), out.display()))
}

/// Deletes the pages of the last time, and nothing else.
fn clear(folder: &Path) -> std::io::Result<()> {
    if !folder.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            clear(&path)?;
            // Fails if something else is in there, as it should.
            _ = std::fs::remove_dir(&path);
        } else if path.extension().is_some_and(|e| e == "md") {
            let text = std::fs::read_to_string(&path)?;
            if text.lines().take(12).any(|l| l == MARK) {
                std::fs::remove_file(&path)?;
            }
        }
    }
    Ok(())
}

fn cargo(folder: &Path) -> Command {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo.current_dir(folder);
    cargo
}

fn read(workspace: &Path) -> Result<Vec<Package>, String> {
    let output = cargo(workspace)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .map_err(|e| format!("cargo: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let data: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let root = PathBuf::from(data["workspace_root"].as_str().unwrap_or("."));
    let target = PathBuf::from(data["target_directory"].as_str().unwrap_or("target"));

    // JSON is not stable yet, and the compiler wants to hear that we know.
    let status = cargo(workspace)
        .args(["doc", "--workspace", "--lib", "--no-deps", "--all-features"])
        .env("RUSTC_BOOTSTRAP", "1")
        .env("RUSTDOCFLAGS", "-Z unstable-options --output-format json")
        .status()
        .map_err(|e| format!("cargo doc: {e}"))?;
    if !status.success() {
        return Err("cargo doc has failed".into());
    }
    let mut all = Vec::new();
    for package in list(&data["packages"]) {
        let is_library = |t: &&Value| list(&t["kind"]).iter().any(|k| k == "lib");
        let Some(library) = list(&package["targets"]).iter().find(is_library) else {
            continue;
        };
        let krate = text(&library["name"]).replace('-', "_");
        let path = target.join("doc").join(format!("{krate}.json"));
        let json = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let json: Value = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
        let format = json["format_version"].as_u64().unwrap_or(0);
        if format != FORMAT && all.is_empty() {
            eprintln!("this compiler writes format {format} and not {FORMAT}: check the pages");
        }
        let manifest = PathBuf::from(text(&package["manifest_path"]));
        let folder = manifest.parent().unwrap_or(&root);
        let folder = folder.strip_prefix(&root).unwrap_or(folder);
        // Those are for reading, and nobody builds on them.
        if folder.starts_with("samples") {
            continue;
        }
        all.push(Package {
            name: text(&package["name"]).to_owned(),
            krate,
            about: text(&package["description"]).to_owned(),
            folder: folder.to_string_lossy().replace('\\', "/"),
            data: json,
        });
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(all)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// Something public, under the name that others use.
#[derive(Clone, Copy)]
struct Item<'a> {
    name: &'a str,
    /// Such as `struct` or `function`.
    kind: &'a str,
    item: &'a Value,
}
impl<'a> Item<'a> {
    fn new(item: &'a Value, name: Option<&'a str>) -> Option<Self> {
        let kind = item["inner"].as_object()?.keys().next()?;
        let name = name.unwrap_or(text(&item["name"]));
        Some(Self { name, kind, item })
    }
    fn inner(&self) -> &'a Value {
        &self.item["inner"][self.kind]
    }
    fn docs(&self) -> &'a str {
        text(&self.item["docs"])
    }
    fn has_page(&self) -> bool {
        matches!(self.kind, "struct" | "enum" | "trait" | "union")
    }
}

impl Package {
    fn get(&self, id: &Value) -> Option<&Value> {
        self.data["index"].get(id.to_string())
    }

    /// Everything that others can use, by name.
    fn public(&self) -> Vec<Item<'_>> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        self.walk(&self.data["root"], &mut found, &mut seen);
        found.sort_by_key(|i| i.name.to_lowercase());
        found
    }

    fn walk<'a>(&'a self, module: &Value, found: &mut Vec<Item<'a>>, seen: &mut HashSet<String>) {
        let Some(module) = self.get(module) else {
            return;
        };
        for id in list(&module["inner"]["module"]["items"]) {
            let Some(item) = self.get(id) else { continue };
            if !seen.insert(id.to_string()) {
                continue;
            }
            let Some(item) = Item::new(item, None) else {
                continue;
            };
            match item.kind {
                "module" => self.walk(id, found, seen),
                "use" => {
                    let of = item.inner();
                    if of["is_glob"] == true {
                        self.walk(&of["id"], found, seen);
                    } else if let Some(real) = self.get(&of["id"])
                        && seen.insert(of["id"].to_string())
                    {
                        if real["inner"].get("module").is_some() {
                            self.walk(&of["id"], found, seen);
                        } else {
                            found.extend(Item::new(real, of["name"].as_str()));
                        }
                    }
                }
                _ => found.push(item),
            }
        }
    }
}

impl Book {
    /// Learns from the facades how games write names.
    fn find_facades(&mut self) {
        // The one for servers first, as clients have everything of it too.
        for krate in ["astra_engine", "astra_engine_client"] {
            let Some(package) = self.packages.iter().find(|p| p.krate == krate) else {
                continue;
            };
            let mut read = |id: &Value, prelude: bool| {
                let Some(module) = package.get(id) else {
                    return;
                };
                for id in list(&module["inner"]["module"]["items"]) {
                    let of = &package.get(id).unwrap_or(&Value::Null)["inner"]["use"];
                    let (source, name) = (text(&of["source"]), text(&of["name"]));
                    let from = source.split("::").next().unwrap_or_default().to_owned();
                    if prelude && of["is_glob"] != true {
                        let path = format!("{krate}::prelude::*");
                        let key = (from, name.to_owned());
                        self.facade.preludes.entry(key).or_insert(path);
                    } else if !prelude && source == from && !name.is_empty() {
                        let path = format!("{krate}::{name}");
                        self.facade.crates.entry(from).or_insert(path);
                    }
                }
            };
            let root = &package.data["root"];
            read(root, false);
            let modules = package
                .get(root)
                .map(|r| list(&r["inner"]["module"]["items"]));
            for id in modules.unwrap_or_default() {
                if package.get(id).is_some_and(|m| m["name"] == "prelude") {
                    read(id, true);
                }
            }
            // Modules that gather several crates, such as `scene`.
            for module in modules
                .unwrap_or_default()
                .iter()
                .filter_map(|i| package.get(i))
            {
                if module["name"] == "prelude" {
                    continue;
                }
                for id in list(&module["inner"]["module"]["items"]) {
                    let of = &package.get(id).unwrap_or(&Value::Null)["inner"]["use"];
                    let (source, name) = (text(&of["source"]), text(&of["name"]));
                    if of["is_glob"] == true || name.is_empty() {
                        continue;
                    }
                    let from = source.split("::").next().unwrap_or_default().to_owned();
                    let path = format!("{krate}::{}::{name}", text(&module["name"]));
                    let key = (from, name.to_owned());
                    self.facade.preludes.entry(key).or_insert(path);
                }
            }
        }
    }

    fn index(&self) -> String {
        let mut page = front(
            "API",
            "Every public type of Astra Engine and its gems.",
            &[],
        );
        page += "Made from the comments in the code by `ae docs`. Do not edit these pages: \
                 change the comment, and run the command again.\n\n";
        for (title, is_gem) in [("Engine", false), ("Gems", true)] {
            let all = self.packages.iter();
            let all = all.filter(|p| p.folder.starts_with("gems/") == is_gem);
            let rows: Vec<_> = all
                .map(|p| [format!("[{0}]({0}/index.md)", p.name), cell(&p.about)])
                .collect();
            page += &table(title, ["Package", "What it is"], &rows);
        }
        page
    }
}

/// Writes the pages of one package.
struct Writer<'a> {
    book: &'a Book,
    package: &'a Package,
    /// Where everything of this package is described.
    spots: HashMap<String, Spot>,
}

impl<'a> Writer<'a> {
    fn new(book: &'a Book, package: &'a Package, items: &[Item<'a>]) -> Self {
        let mut spots = HashMap::new();
        let mut add = |id: &Value, page: &str, anchor: Option<&str>| {
            let spot = Spot {
                page: page.to_owned(),
                anchor: anchor.map(slug),
            };
            spots.insert(id.to_string(), spot);
        };
        for item in items {
            if !item.has_page() {
                let page = format!("{}/index.md", package.name);
                add(&item.item["id"], &page, Some(item.name));
                continue;
            }
            let page = format!("{}/{}.md", package.name, slug(item.name));
            add(&item.item["id"], &page, None);
            let inner = item.inner();
            let fields = &inner["kind"]["plain"]["fields"];
            let members = [fields, &inner["variants"], &inner["items"]];
            for id in members.into_iter().flat_map(list) {
                add(id, &page, package.get(id).map(|m| text(&m["name"])));
            }
            for id in list(&inner["impls"]) {
                let Some(own) = package.get(id).map(|i| &i["inner"]["impl"]) else {
                    continue;
                };
                if own["trait"].is_null() {
                    for id in list(&own["items"]) {
                        add(id, &page, package.get(id).map(|m| text(&m["name"])));
                    }
                }
            }
        }
        Self {
            book,
            package,
            spots,
        }
    }

    /// Where something is described, if it is in these pages.
    fn spot(&self, id: &Value) -> Option<Spot> {
        if let Some(spot) = self.spots.get(&id.to_string()) {
            return Some(spot.clone());
        }
        let path = &self.package.data["paths"][id.to_string()];
        let names = list(&path["path"]);
        let krate = text(names.first()?).to_owned();
        let spot = |i: usize| {
            let name = text(names.get(names.len().checked_sub(i)?)?).to_owned();
            self.book.pages.get(&(krate.clone(), name)).cloned()
        };
        // A variant is on the page of its enum.
        spot(1).or_else(|| {
            let mut spot = spot(2)?;
            spot.anchor = Some(slug(text(names.last()?)));
            Some(spot)
        })
    }

    /// The same as a link. All pages are in the folder of their package.
    fn link(&self, id: &Value) -> Option<String> {
        let Spot { page, anchor } = self.spot(id)?;
        let own = format!("{}/", self.package.name);
        let mut link = match page.strip_prefix(&own) {
            Some(page) => page.to_owned(),
            None => format!("../{page}"),
        };
        if let Some(anchor) = anchor {
            _ = write!(link, "#{anchor}");
        }
        Some(link)
    }

    /// The comment of an item, with headings below a level and links that work.
    fn docs(&self, item: &Value, level: usize) -> String {
        let links = item["links"].as_object();
        let link =
            |name: &str| -> Option<Option<String>> { links?.get(name).map(|id| self.link(id)) };
        let mut out = String::new();
        let mut code: Option<bool> = None;
        for line in text(&item["docs"]).lines() {
            if let Some(info) = line.trim_start().strip_prefix("```") {
                if code.is_some() {
                    code = None;
                    out += "```\n";
                } else {
                    let words = ["", "no_run", "ignore", "should_panic", "compile_fail"];
                    let first = info.split(',').next().unwrap_or_default().trim();
                    let is_rust = words.contains(&first) || first == "rust";
                    code = Some(is_rust);
                    _ = writeln!(out, "```{}", if is_rust { "rust" } else { first });
                }
                continue;
            }
            match code {
                // Lines that only the test of an example needs.
                Some(true) if line.trim() == "#" || line.trim_start().starts_with("# ") => {}
                Some(_) => {
                    out += line;
                    out.push('\n');
                }
                None => {
                    if line.starts_with('#') {
                        out += &"#".repeat(level);
                    }
                    out += &relink(line, &link);
                    out.push('\n');
                }
            }
        }
        out
    }

    /// The first sentence of the comment, for tables.
    fn short(&self, item: &Value) -> String {
        let docs = self.docs(item, 0);
        let first = docs.split("\n\n").next().unwrap_or_default();
        cell(sentence(&first.replace('\n', " ")))
    }

    /// A type as a link, if it has a page.
    fn typed(&self, kind: &Value) -> String {
        let name = cell(&format!("`{}`", ty(kind)));
        match self.find(kind) {
            Some(link) => format!("[{name}]({link})"),
            None => name,
        }
    }

    /// The page of the first type in a type that has one.
    fn find(&self, kind: &Value) -> Option<String> {
        if let Some(path) = kind.get("resolved_path")
            && let Some(link) = self.link(&path["id"])
        {
            return Some(link);
        }
        match kind {
            Value::Object(all) => all.values().find_map(|v| self.find(v)),
            Value::Array(all) => all.iter().find_map(|v| self.find(v)),
            _ => None,
        }
    }

    /// How a game brings something into scope.
    fn import(&self, name: &str) -> String {
        let (krate, facade) = (&self.package.krate, &self.book.facade);
        let key = (krate.clone(), name.to_owned());
        if let Some(path) = facade.preludes.get(&key) {
            return format!("use {path};");
        }
        let path = facade.crates.get(krate).unwrap_or(krate);
        format!("use {path}::{name};")
    }

    fn package(&self, items: &[Item<'a>]) -> String {
        let package = self.package;
        let Some(root) = package.get(&package.data["root"]) else {
            return String::new();
        };
        let facts = [("source", package.folder.as_str())];
        let mut page = front(&package.name, &package.about, &facts);
        if let Some(path) = self.book.facade.crates.get(&package.krate) {
            _ = writeln!(page, "In games it is `{path}`.\n");
        }
        page += &self.docs(root, 1);
        page.push('\n');
        // What of another package can be used from here too.
        for id in list(&root["inner"]["module"]["items"]) {
            let of = &package.get(id).unwrap_or(&Value::Null)["inner"]["use"];
            let other = self.book.packages.iter();
            let source = text(&of["source"]);
            if of["is_glob"] == true
                && let Some(other) = other.into_iter().find(|p| p.krate == source)
            {
                let name = &other.name;
                _ = writeln!(
                    page,
                    "It also has everything of [{name}](../{name}/index.md).\n"
                );
            }
        }
        let kinds = [
            ("struct", "Structs"),
            ("enum", "Enums"),
            ("trait", "Traits"),
            ("union", "Unions"),
        ];
        for (kind, title) in kinds {
            let all = items.iter().filter(|i| i.kind == kind);
            let rows: Vec<_> = all
                .map(|i| {
                    let link = format!("[`{0}`]({1}.md)", i.name, slug(i.name));
                    [link, self.short(i.item)]
                })
                .collect();
            page += &table(title, ["Name", "What it is"], &rows);
        }
        let kinds = [
            ("macro", "Macros"),
            ("proc_macro", "Macros"),
            ("function", "Functions"),
            ("constant", "Constants"),
            ("static", "Statics"),
            ("type_alias", "Type aliases"),
        ];
        for (kind, title) in kinds {
            let mut all = items.iter().filter(|i| i.kind == kind).peekable();
            if all.peek().is_some() {
                _ = writeln!(page, "## {title}\n");
            }
            for item in all {
                page += &self.member(item, 3);
            }
        }
        page
    }

    /// A function, constant or the like, under a heading of its own.
    fn member(&self, item: &Item<'_>, level: usize) -> String {
        let Item { name, kind, .. } = *item;
        let inner = item.inner();
        let mut out = format!("{} {name}\n\n", "#".repeat(level));
        let code = match kind {
            "function" => signature(name, inner),
            "constant" => {
                let value = text(&inner["const"]["expr"]);
                format!("const {name}: {} = {value};", ty(&inner["type"]))
            }
            "assoc_const" => match text(&inner["value"]) {
                "" => format!("const {name}: {};", ty(&inner["type"])),
                value => format!("const {name}: {} = {value};", ty(&inner["type"])),
            },
            "static" => format!("static {name}: {};", ty(&inner["type"])),
            "type_alias" => format!("type {name} = {};", ty(&inner["type"])),
            "assoc_type" => format!("type {name};"),
            _ => String::new(),
        };
        if !code.is_empty() {
            _ = writeln!(out, "```rust\n{code}\n```\n");
        }
        out += &self.docs(item.item, level);
        out.push('\n');
        if kind == "function" {
            let sig = &inner["sig"];
            let inputs = list(&sig["inputs"]).iter().filter(|i| i[0] != "self");
            let inputs: Vec<String> = inputs
                .map(|i| format!("- `{}`: {}\n", text(&i[0]), self.typed(&i[1])))
                .collect();
            if !inputs.is_empty() {
                _ = writeln!(out, "**Parameters**\n\n{}", inputs.concat());
            }
            if !sig["output"].is_null() {
                _ = writeln!(out, "**Returns** {}\n", self.typed(&sig["output"]));
            }
        }
        out
    }

    /// Members under one heading, first as a table if there are several.
    fn members(&self, title: &str, all: &[Item<'_>]) -> String {
        if all.is_empty() {
            return String::new();
        }
        let mut out = String::new();
        if all.len() > 3 {
            let rows: Vec<_> = all
                .iter()
                .map(|m| {
                    let link = format!("[`{0}`](#{1})", m.name, slug(m.name));
                    [link, self.short(m.item)]
                })
                .collect();
            out += &table(title, ["Name", "What it does"], &rows);
        } else {
            _ = writeln!(out, "## {title}\n");
        }
        for member in all {
            out += &self.member(member, 3);
        }
        out
    }

    fn items(&self, ids: &Value) -> Vec<Item<'a>> {
        let all = list(ids).iter().filter_map(|id| self.package.get(id));
        all.filter_map(|i| Item::new(i, None)).collect()
    }

    /// The page of a type or a trait.
    fn item(&self, item: &Item<'a>) -> String {
        let inner = item.inner();
        let impls = self.items(&inner["impls"]);
        let mut traits: Vec<&str> = impls
            .iter()
            .map(Item::inner)
            // Others come from rules about all types, which nobody wants to read.
            .filter(|i| i["is_synthetic"] == false && i["blanket_impl"].is_null())
            .filter(|i| i["is_negative"] == false)
            .filter_map(|i| text(&i["trait"]["path"]).rsplit("::").next())
            .filter(|t| !t.is_empty() && *t != "StructuralPartialEq")
            .collect();
        traits.sort_unstable();
        traits.dedup();
        let roles = [
            "Resource",
            "Component",
            "Gem",
            "Script",
            "SystemSet",
            "Message",
            "Event",
        ];
        let role = roles.into_iter().find(|r| traits.contains(r));
        let kind = role.map_or(item.kind.to_owned(), str::to_lowercase);

        let span = &item.item["span"];
        let source = text(&span["filename"]).replace('\\', "/");
        let facts = [
            ("kind", kind.as_str()),
            ("package", self.package.name.as_str()),
            ("source", source.as_str()),
        ];
        let about = plain(sentence(&item.docs().replace('\n', " ")));
        let mut page = front(item.name, &about, &facts);
        _ = writeln!(page, "```rust\n{}\n```\n", self.import(item.name));
        page += &self.docs(item.item, 1);
        page.push('\n');

        for attr in list(&item.item["attrs"]) {
            let attr = text(&attr["other"]).replace('\n', " ");
            let inside = attr.strip_prefix("#[require(");
            if let Some(needs) = inside.and_then(|a| a.strip_suffix(")]")) {
                let needs = needs.split_whitespace().collect::<Vec<_>>().join(" ");
                _ = writeln!(page, "An entity that gets it also gets `{needs}`.\n");
            }
        }

        match item.kind {
            "struct" | "union" => {
                let fields = self.items(&inner["kind"]["plain"]["fields"]);
                page += &self.fields("Fields", &fields);
                let tuple = self.items(&inner["kind"]["tuple"]);
                page += &self.fields("Fields", &tuple);
            }
            "enum" => page += &self.variants(&self.items(&inner["variants"])),
            _ => {}
        }
        if item.kind == "trait" {
            let has_body = |i: &&Item<'_>| i.inner()["has_body"] == true;
            let all = self.items(&inner["items"]);
            let (own, needed): (Vec<_>, Vec<_>) = all.iter().partition(has_body);
            page += &self.members("What it needs", &needed);
            page += &self.members("What it has", &own);
        }
        let own = impls.iter().map(Item::inner);
        let own = own.filter(|i| i["trait"].is_null());
        let own: Vec<_> = own.flat_map(|i| self.items(&i["items"])).collect();
        let is_public = |i: &&Item<'_>| i.item["visibility"] == "public";
        let own: Vec<_> = own.iter().filter(is_public).copied().collect();
        let (functions, constants): (Vec<_>, Vec<_>) =
            own.into_iter().partition(|i| i.kind == "function");
        page += &self.members("Constants", &constants);
        page += &self.members("Functions", &functions);
        if !traits.is_empty() {
            let traits: Vec<String> = traits.iter().map(|t| format!("`{t}`")).collect();
            _ = writeln!(page, "## Traits\n\n{}\n", traits.join(", "));
        }
        page
    }

    fn fields(&self, title: &str, fields: &[Item<'_>]) -> String {
        if fields.is_empty() {
            return String::new();
        }
        let mut out = format!("## {title}\n\n");
        for field in fields {
            let kind = self.typed(field.inner());
            _ = writeln!(out, "### {}\n\n{kind}\n", field.name);
            out += &self.docs(field.item, 3);
            out.push('\n');
        }
        out
    }

    fn variants(&self, variants: &[Item<'_>]) -> String {
        if variants.is_empty() {
            return String::new();
        }
        let mut out = "## Variants\n\n".to_owned();
        for variant in variants {
            _ = writeln!(out, "### {}\n", variant.name);
            out += &self.docs(variant.item, 3);
            out.push('\n');
            let kind = &variant.inner()["kind"];
            let named = self.items(&kind["struct"]["fields"]);
            let numbered = self.items(&kind["tuple"]);
            for field in named.iter().chain(&numbered) {
                let about = self.short(field.item);
                let name = match field.name.parse::<u8>() {
                    Ok(_) => String::new(),
                    Err(_) => format!("`{}`: ", field.name),
                };
                let kind = self.typed(field.inner());
                let line = format!("- {name}{kind}. {about}");
                out += line.trim_end_matches([' ', '.']);
                out.push('\n');
            }
            out.push('\n');
        }
        out
    }
}

/// The beginning of a page, which a site reads for its menus.
fn front(title: &str, about: &str, facts: &[(&str, &str)]) -> String {
    let quote = |t: &str| Value::from(t).to_string();
    let mut page = format!("---\ntitle: {}\n", quote(title));
    _ = writeln!(page, "description: {}", quote(about));
    for (name, value) in facts {
        _ = writeln!(page, "{name}: {}", quote(value));
    }
    _ = writeln!(page, "{MARK}\n---\n\n# {title}\n");
    page
}

fn table(title: &str, names: [&str; 2], rows: &[[String; 2]]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut out = format!("## {title}\n\n| {} | {} |\n|---|---|\n", names[0], names[1]);
    for [a, b] in rows {
        _ = writeln!(out, "| {a} | {b} |");
    }
    out.push('\n');
    out
}

/// Text for a table, in which a line ends the row and `|` the cell.
fn cell(text: &str) -> String {
    text.replace('\n', " ").replace('|', "\\|")
}

/// Up to the first full stop that ends a sentence.
fn sentence(text: &str) -> &str {
    let mut in_code = false;
    let mut before = ' ';
    for (i, c) in text.char_indices() {
        match c {
            '`' => in_code = !in_code,
            ' ' if before == '.' && !in_code => {
                let next = text[i..].trim_start().chars().next();
                let is_short = text[..i].ends_with("e.g.") || text[..i].ends_with("i.e.");
                if !is_short && next.is_none_or(|c| !c.is_lowercase()) {
                    return &text[..i];
                }
            }
            _ => {}
        }
        before = c;
    }
    text.trim_end()
}

/// Without the signs of links and code.
fn plain(text: &str) -> String {
    let none = |_: &str| Some(None);
    relink(text, &none).replace('`', "")
}

/// Turns the links of comments into those of pages. `link` gives nothing for what is no link,
/// and `Some(None)` for something without a page, of which only the text stays.
fn relink(line: &str, link: &dyn Fn(&str) -> Option<Option<String>>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(i) = rest.find(['[', '`']) {
        out += &rest[..i];
        rest = &rest[i..];
        if rest.starts_with('`') {
            // Code is copied as it is.
            let end = rest[1..].find('`').map_or(rest.len(), |e| e + 2);
            out += &rest[..end];
            rest = &rest[end..];
            continue;
        }
        let Some(end) = closing(rest) else {
            out += rest;
            return out;
        };
        let name = &rest[1..end];
        let after = &rest[end + 1..];
        let (target, used) = match after
            .strip_prefix('(')
            .and_then(|a| Some((a, a.find(')')?)))
        {
            Some((inside, close)) => (&inside[..close], close + 2),
            None => (name, 0),
        };
        match link(target) {
            Some(Some(to)) => _ = write!(out, "[{name}]({to})"),
            Some(None) if used > 0 || name.starts_with('`') => out += name,
            // Not ours, such as a page in the web.
            _ => out += &rest[..end + 1 + used],
        }
        rest = &after[used..];
    }
    out + rest
}

/// Where the bracket at the beginning is closed.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut in_code = false;
    for (i, c) in text.char_indices() {
        match c {
            '`' => in_code = !in_code,
            '[' if !in_code => depth += 1,
            ']' if !in_code => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The name of a page or a heading in an address.
fn slug(name: &str) -> String {
    name.to_lowercase()
}

/// At most one empty line in a row, and one line end at the end.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    let mut was_empty = true;
    for line in text.lines() {
        in_code ^= line.starts_with("```");
        let line = if in_code { line } else { line.trim_end() };
        if line.is_empty() && was_empty && !in_code {
            continue;
        }
        was_empty = line.is_empty();
        out += line;
        out.push('\n');
    }
    out.truncate(out.trim_end().len());
    out + "\n"
}

fn joined(values: &[Value], write: impl Fn(&Value) -> String) -> String {
    values.iter().map(write).collect::<Vec<_>>().join(", ")
}

/// A type as Rust writes it, with the last part of every path only.
fn ty(kind: &Value) -> String {
    let Some((name, of)) = kind.as_object().and_then(|k| k.iter().next()) else {
        return if kind == "infer" { "_" } else { "" }.to_owned();
    };
    match name.as_str() {
        "resolved_path" => path(of),
        "generic" | "primitive" => match text(of) {
            "never" => "!".into(),
            name => name.into(),
        },
        "borrowed_ref" => {
            let life = of["lifetime"].as_str().map(|l| format!("{l} "));
            let life = life.unwrap_or_default();
            let is_mut = if of["is_mutable"] == true { "mut " } else { "" };
            format!("&{life}{is_mut}{}", ty(&of["type"]))
        }
        "raw_pointer" => {
            let is_mut = if of["is_mutable"] == true {
                "mut"
            } else {
                "const"
            };
            format!("*{is_mut} {}", ty(&of["type"]))
        }
        "tuple" => match list(of) {
            [one] => format!("({},)", ty(one)),
            all => format!("({})", joined(all, ty)),
        },
        "slice" => format!("[{}]", ty(of)),
        "array" => format!("[{}; {}]", ty(&of["type"]), text(&of["len"])),
        "impl_trait" => format!("impl {}", bounds(of)),
        "dyn_trait" => {
            let mut all: Vec<String> = list(&of["traits"])
                .iter()
                .map(|t| path(&t["trait"]))
                .collect();
            all.extend(of["lifetime"].as_str().map(str::to_owned));
            format!("dyn {}", all.join(" + "))
        }
        "function_pointer" => {
            let sig = &of["sig"];
            let inputs = joined(list(&sig["inputs"]), |i| ty(&i[1]));
            format!("fn({inputs}){}", returns(&sig["output"]))
        }
        "qualified_path" => {
            let own = ty(&of["self_type"]);
            let name = text(&of["name"]);
            match text(&of["trait"]["path"]) {
                "" => format!("{own}::{name}"),
                _ if own == "Self" => format!("Self::{name}"),
                _ => format!("<{own} as {}>::{name}", path(&of["trait"])),
            }
        }
        _ => "_".into(),
    }
}

fn returns(output: &Value) -> String {
    match output {
        Value::Null => String::new(),
        output => format!(" -> {}", ty(output)),
    }
}

fn path(path: &Value) -> String {
    let name = text(&path["path"]).rsplit("::").next().unwrap_or_default();
    let args = &path["args"];
    let angle = &args["angle_bracketed"];
    if angle.is_object() {
        let arg = |a: &Value| match a["lifetime"].as_str() {
            Some(life) => life.to_owned(),
            None if a["const"].is_object() => text(&a["const"]["expr"]).to_owned(),
            None => ty(&a["type"]),
        };
        let mut all: Vec<String> = list(&angle["args"]).iter().map(arg).collect();
        all.extend(list(&angle["constraints"]).iter().map(|c| {
            let name = text(&c["name"]);
            match &c["binding"]["equality"]["type"] {
                Value::Null => format!("{name}: {}", bounds(&c["binding"]["constraint"])),
                kind => format!("{name} = {}", ty(kind)),
            }
        }));
        if !all.is_empty() {
            return format!("{name}<{}>", all.join(", "));
        }
    }
    let round = &args["parenthesized"];
    if round.is_object() {
        let inputs = joined(list(&round["inputs"]), ty);
        return format!("{name}({inputs}){}", returns(&round["output"]));
    }
    name.to_owned()
}

fn bounds(all: &Value) -> String {
    let one = |b: &Value| {
        let of = &b["trait_bound"];
        if of.is_object() {
            let maybe = if of["modifier"] == "maybe" { "?" } else { "" };
            return format!("{maybe}{}", path(&of["trait"]));
        }
        text(&b["outlives"]).to_owned()
    };
    let all: Vec<String> = list(all)
        .iter()
        .map(one)
        .filter(|b| !b.is_empty())
        .collect();
    all.join(" + ")
}

/// The first line of a function.
fn signature(name: &str, function: &Value) -> String {
    let (sig, header) = (&function["sig"], &function["header"]);
    let mut out = String::new();
    for word in ["const", "async", "unsafe"] {
        if header[format!("is_{word}")] == true {
            out += word;
            out.push(' ');
        }
    }
    let generics = &function["generics"];
    let mut params = Vec::new();
    for param in list(&generics["params"]) {
        let (name, kind) = (text(&param["name"]), &param["kind"]);
        // `impl Trait` is written where it is used.
        if kind["type"]["is_synthetic"] == true {
            continue;
        }
        let needs = bounds(&kind["type"]["bounds"]);
        params.push(match needs.as_str() {
            _ if kind["const"].is_object() => {
                format!("const {name}: {}", ty(&kind["const"]["type"]))
            }
            "" => name.to_owned(),
            needs => format!("{name}: {needs}"),
        });
    }
    _ = write!(out, "fn {name}");
    if !params.is_empty() {
        _ = write!(out, "<{}>", params.join(", "));
    }
    let input = |i: &Value| {
        let (name, kind) = (text(&i[0]), ty(&i[1]));
        match (name, kind.as_str()) {
            ("self", "Self") => "self".to_owned(),
            ("self", "&Self") => "&self".to_owned(),
            ("self", "&mut Self") => "&mut self".to_owned(),
            _ => format!("{name}: {kind}"),
        }
    };
    let inputs: Vec<String> = list(&sig["inputs"]).iter().map(input).collect();
    let end = returns(&sig["output"]);
    let line = format!("{out}({}){end}", inputs.join(", "));
    let mut line = if line.len() <= 88 {
        line
    } else {
        format!("{out}(\n    {},\n){end}", inputs.join(",\n    "))
    };
    let rules = list(&generics["where_predicates"]).iter();
    let rules: Vec<String> = rules
        .filter_map(|r| {
            let of = &r["bound_predicate"];
            let needs = bounds(&of["bounds"]);
            (!needs.is_empty()).then(|| format!("    {}: {needs}", ty(&of["type"])))
        })
        .collect();
    if !rules.is_empty() {
        _ = write!(line, "\nwhere\n{}", rules.join(",\n"));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_of_comments_become_links_of_pages() {
        let link = |name: &str| match name {
            "`Walk`" | "crate::Walk" => Some(Some("walk.md".to_owned())),
            "`Vec3`" | "glam::Vec3" => Some(None),
            _ => None,
        };
        let line = "Uses [`Walk`], [it](crate::Walk), [`Vec3`], [three](glam::Vec3), `[a]`, \
                    [web](https://a.b) and [x].";
        let expected = "Uses [`Walk`](walk.md), [it](walk.md), `Vec3`, three, `[a]`, \
                        [web](https://a.b) and [x].";
        assert_eq!(relink(line, &link), expected);
        assert_eq!(plain("A [`Walk`] of `1.5 m`."), "A Walk of 1.5 m.");
    }

    #[test]
    fn the_first_sentence_ends_at_its_full_stop() {
        assert_eq!(sentence("It is 1.5 m high. More."), "It is 1.5 m high.");
        assert_eq!(sentence("Like `a. B` it is"), "Like `a. B` it is");
        assert_eq!(sentence("Some, e.g. This one. No"), "Some, e.g. This one.");
    }

    #[test]
    fn a_small_package_gets_its_pages() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let file = |name: &str, text: &str| {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let manifest = "[package]\nname = \"zoo-gem\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
                        description = \"Animals.\"\n[workspace]\n";
        file("Cargo.toml", manifest);
        let code = r"//! Animals.
//!
//! # Food
//!
//! See [`Cat::feed`].
mod inside {
    /// It sleeps. A lot.
    #[derive(Clone, Default)]
    pub struct Cat {
        /// In kilograms.
        pub weight: f32,
        hidden: u8,
    }
    impl Cat {
        /// Gives it [food](Food).
        ///
        /// ```
        /// # let hidden = 1;
        /// let shown = 2;
        /// ```
        pub fn feed(&mut self, food: Option<&Food>, often: u32) -> Vec<f32> {
            _ = (food, often, self.hidden);
            vec![]
        }
        fn secret(&self) {}
    }
    /// What animals eat.
    pub enum Food {
        /// From the sea.
        Fish {
            /// How long.
            length: f32,
        },
    }
    /// Nobody can use it.
    pub struct Lost;
}
pub use inside::{Cat, Food};
/// How many there are.
pub const MOST: u32 = 3;
";
        file("src/lib.rs", code);
        let out = root.join("docs/api");
        file("docs/api/own.md", "# Written by hand\n");
        file("docs/api/zoo-gem/old.md", "---\ngenerated: true\n---\n");
        write(root, &out).unwrap();
        let page = |name: &str| std::fs::read_to_string(out.join(name)).unwrap();
        let cat = page("zoo-gem/cat.md");
        for part in [
            "title: \"Cat\"\ndescription: \"It sleeps.\"\nkind: \"struct\"\n",
            "use zoo_gem::Cat;",
            "### weight\n\n`f32`\n\nIn kilograms.\n",
            "fn feed(&mut self, food: Option<&Food>, often: u32) -> Vec<f32>",
            "Gives it [food](food.md).",
            "```rust\nlet shown = 2;\n```",
            "- `food`: [`Option<&Food>`](food.md)\n- `often`: `u32`\n",
            "**Returns** `Vec<f32>`",
            "`Clone`, `Default`",
        ] {
            assert!(cat.contains(part), "no {part:?} in\n{cat}");
        }
        assert!(!cat.contains("secret") && !cat.contains("let hidden"));
        assert!(page("zoo-gem/food.md").contains("### Fish\n\nFrom the sea.\n\n- `length`: `f32`"));
        let index = page("zoo-gem/index.md");
        for part in [
            "## Food\n\nSee [`Cat::feed`](cat.md#feed).",
            "| [`Cat`](cat.md) | It sleeps. |",
            "const MOST: u32 = 3;",
        ] {
            assert!(index.contains(part), "no {part:?} in\n{index}");
        }
        assert!(page("index.md").contains("[zoo-gem](zoo-gem/index.md)"));
        // What people have written stays, and what is gone goes.
        assert!(out.join("own.md").is_file());
        assert!(!out.join("zoo-gem/old.md").exists() && !out.join("zoo-gem/lost.md").exists());
    }
}
