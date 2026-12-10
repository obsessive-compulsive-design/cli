//! The map as JSON (`sjs map --format json`): written with the keys in one order and
//! read back by the same reader, so two runs over one program write the same bytes.

use crate::model::{ClassEntry, Dependency, Export, Map, Member, ModuleEntry, Reach, Shape};
use sjs_diag::Json;

/// The version of the document's form.
pub const MAP_VERSION: i64 = 1;

fn texts(list: &[String]) -> Json {
    Json::List(list.iter().map(|text| Json::text(text)).collect())
}

fn members(list: &[Member]) -> Json {
    let members = list.iter().map(|member| {
        Json::map(vec![
            ("name", Json::text(&member.name)),
            ("type", Json::text(&member.ty)),
        ])
    });
    Json::List(members.collect())
}

fn missing(what: &str) -> String {
    format!("`{what}` is missing or of another kind")
}

fn list(of: &Json, key: &str) -> Result<Vec<Json>, String> {
    let list = of.get(key).and_then(Json::as_list);
    list.map(<[Json]>::to_vec).ok_or_else(|| missing(key))
}

fn text(of: &Json, key: &str) -> Result<String, String> {
    let text = of.get(key).and_then(Json::as_text);
    text.map(str::to_owned).ok_or_else(|| missing(key))
}

fn read_texts(of: &Json, key: &str) -> Result<Vec<String>, String> {
    let read = |item: Json| {
        item.as_text()
            .map(str::to_owned)
            .ok_or_else(|| missing(key))
    };
    list(of, key)?.into_iter().map(read).collect()
}

fn read_members(of: &Json, key: &str) -> Result<Vec<Member>, String> {
    let read = |item: Json| {
        Ok(Member {
            name: text(&item, "name")?,
            ty: text(&item, "type")?,
        })
    };
    list(of, key)?.into_iter().map(read).collect()
}

impl Map {
    /// The map as JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        let modules = self.modules.iter().map(|module| {
            let exports = module.exports.iter().map(|export| {
                Json::map(vec![
                    ("name", Json::text(&export.name)),
                    ("signature", Json::text(&export.signature)),
                ])
            });
            Json::map(vec![
                ("path", Json::text(&module.path)),
                ("pure", Json::Bool(module.pure)),
                ("exports", Json::List(exports.collect())),
                ("globals", texts(&module.globals)),
            ])
        });
        let dependencies = self.dependencies.iter().map(|module| {
            Json::map(vec![
                ("path", Json::text(&module.path)),
                (
                    "depth",
                    Json::Int(i64::try_from(module.depth).unwrap_or(i64::MAX)),
                ),
                ("imports", texts(&module.imports)),
            ])
        });
        let classes = self.classes.iter().map(|class| {
            Json::map(vec![
                ("module", Json::text(&class.module)),
                ("name", Json::text(&class.name)),
                ("extends", texts(&class.extends)),
                ("fields", members(&class.fields)),
                ("methods", members(&class.methods)),
            ])
        });
        let shapes = self.shapes.iter().map(|shape| {
            Json::map(vec![
                ("name", Json::text(&shape.name)),
                ("type", Json::text(&shape.ty)),
                ("exports", texts(&shape.exports)),
            ])
        });
        let calls = self.calls.iter().map(|reach| {
            Json::map(vec![
                ("module", Json::text(&reach.module)),
                ("name", Json::text(&reach.name)),
                ("reaches", texts(&reach.reaches)),
            ])
        });
        let types = Json::map(vec![
            ("classes", Json::List(classes.collect())),
            ("shapes", Json::List(shapes.collect())),
        ]);
        let document = Json::map(vec![
            ("version", Json::Int(MAP_VERSION)),
            ("modules", Json::List(modules.collect())),
            ("dependencies", Json::List(dependencies.collect())),
            ("types", types),
            ("calls", Json::List(calls.collect())),
        ]);
        document.write()
    }

    /// Reads a map written by [`Map::to_json`].
    ///
    /// # Errors
    ///
    /// What is wrong: text that is no JSON, another version, or a member that is
    /// missing or of another kind.
    pub fn from_json(written: &str) -> Result<Self, String> {
        let document = Json::read(written)?;
        if document.get("version") != Some(&Json::Int(MAP_VERSION)) {
            return Err(format!("not version {MAP_VERSION} of the map"));
        }
        let mut map = Self::default();
        for module in list(&document, "modules")? {
            let mut exports = Vec::new();
            for export in list(&module, "exports")? {
                exports.push(Export {
                    name: text(&export, "name")?,
                    signature: text(&export, "signature")?,
                });
            }
            let pure = module.get("pure").and_then(Json::as_bool);
            map.modules.push(ModuleEntry {
                path: text(&module, "path")?,
                pure: pure.ok_or_else(|| missing("pure"))?,
                exports,
                globals: read_texts(&module, "globals")?,
            });
        }
        for module in list(&document, "dependencies")? {
            let depth = match module.get("depth") {
                Some(Json::Int(depth)) => usize::try_from(*depth).ok(),
                _ => None,
            };
            map.dependencies.push(Dependency {
                path: text(&module, "path")?,
                depth: depth.ok_or_else(|| missing("depth"))?,
                imports: read_texts(&module, "imports")?,
            });
        }
        let types = document.get("types").ok_or_else(|| missing("types"))?;
        for class in list(types, "classes")? {
            map.classes.push(ClassEntry {
                module: text(&class, "module")?,
                name: text(&class, "name")?,
                extends: read_texts(&class, "extends")?,
                fields: read_members(&class, "fields")?,
                methods: read_members(&class, "methods")?,
            });
        }
        for shape in list(types, "shapes")? {
            map.shapes.push(Shape {
                name: text(&shape, "name")?,
                ty: text(&shape, "type")?,
                exports: read_texts(&shape, "exports")?,
            });
        }
        for reach in list(&document, "calls")? {
            map.calls.push(Reach {
                module: text(&reach, "module")?,
                name: text(&reach, "name")?,
                reaches: read_texts(&reach, "reaches")?,
            });
        }
        Ok(map)
    }
}
