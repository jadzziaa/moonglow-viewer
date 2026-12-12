//! The graph of a module the tests author: two areas listed and one listed
//! without files, doors that lead each way, a dangling trigger, a tag two
//! areas share, and placeables whose scripts jump.

use std::collections::HashMap;

use mg_core::{Codepage, Gender, Language, LocString, ResRef, ResType};
use mg_gff::{Gff, Struct, Value};
use mg_resman::ResKey;

use super::*;

#[derive(Default)]
struct Authored(HashMap<ResKey, Vec<u8>>);

impl Authored {
    fn put(&mut self, name: &str, t: ResType, root: Struct) {
        let mut g = Gff::new(*b"GFF ");
        g.root = root;
        self.0.insert(key(name, t), g.to_bytes().unwrap());
    }

    fn nss(&mut self, name: &str, text: &str) {
        self.0.insert(key(name, ResType::NSS), text.as_bytes().to_vec());
    }
}

impl Source for Authored {
    fn get(&self, key: &ResKey) -> Option<Vec<u8>> {
        self.0.get(key).cloned()
    }

    fn text(&self, s: &LocString) -> String {
        s.shown_in(Language::ENGLISH, Codepage::WINDOWS_1252)
    }

    fn decode(&self, bytes: &[u8]) -> String {
        Codepage::WINDOWS_1252.decode(bytes).into_owned()
    }
}

fn key(name: &str, t: ResType) -> ResKey {
    ResKey::new(ResRef::from_str(name).unwrap(), t)
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn resref(s: &str) -> Value {
    Value::resref(ResRef::from_str(s).unwrap())
}

fn name(s: &str) -> Value {
    Value::LocString(LocString::from_text(Language::ENGLISH, Gender::Male, s))
}

fn obj(fields: &[(&str, Value)]) -> Struct {
    let mut s = Struct::new(0);
    for (l, v) in fields {
        s.set(l, v.clone());
    }
    s
}

fn door(tag: &str, to: &str, flags: u8, x: f32, y: f32) -> Struct {
    obj(&[
        ("Tag", text(tag)),
        ("LinkedTo", text(to)),
        ("LinkedToFlags", Value::Byte(flags)),
        ("X", Value::Float(x)),
        ("Y", Value::Float(y)),
    ])
}

fn trigger(tag: &str, to: &str, x: f32, y: f32) -> Struct {
    let point = |px: f32, py: f32| {
        obj(&[
            ("PointX", Value::Float(px)),
            ("PointY", Value::Float(py)),
            ("PointZ", Value::Float(0.0)),
        ])
    };
    obj(&[
        ("Tag", text(tag)),
        ("LinkedTo", text(to)),
        ("LinkedToFlags", Value::Byte(2)),
        ("XPosition", Value::Float(x)),
        ("YPosition", Value::Float(y)),
        ("ZPosition", Value::Float(0.0)),
        ("Geometry", Value::List(vec![point(0.0, 0.0), point(2.0, 0.0), point(2.0, 4.0)])),
    ])
}

fn waypoint(tag: &str, x: f32, y: f32) -> Struct {
    obj(&[("Tag", text(tag)), ("XPosition", Value::Float(x)), ("YPosition", Value::Float(y))])
}

fn placeable(tag: &str, on_used: &str, x: f32, y: f32) -> Struct {
    obj(&[
        ("Tag", text(tag)),
        ("OnUsed", resref(on_used)),
        ("X", Value::Float(x)),
        ("Y", Value::Float(y)),
    ])
}

fn area(src: &mut Authored, area: &str, label: &str, flags: u32, size: i32, git: Struct) {
    let are = obj(&[
        ("Name", name(label)),
        ("Tag", text(&area.to_uppercase())),
        ("Tileset", resref("tms01")),
        ("Width", Value::Int(size)),
        ("Height", Value::Int(size)),
        ("Flags", Value::Dword(flags)),
    ]);
    src.put(area, ResType::ARE, are);
    src.put(area, ResType::GIT, git);
}

fn git(
    doors: Vec<Struct>,
    triggers: Vec<Struct>,
    waypoints: Vec<Struct>,
    placeables: Vec<Struct>,
) -> Struct {
    obj(&[
        ("Door List", Value::List(doors)),
        ("TriggerList", Value::List(triggers)),
        ("WaypointList", Value::List(waypoints)),
        ("Placeable List", Value::List(placeables)),
    ])
}

fn authored() -> Authored {
    let mut src = Authored::default();
    let list = ["town", "ghost", "inn"].iter().map(|a| obj(&[("Area_Name", resref(a))])).collect();
    src.put(
        "module",
        ResType::IFO,
        obj(&[
            ("Mod_Name", name("Test Vale")),
            ("Mod_Tag", text("TESTVALE")),
            ("Mod_Entry_Area", resref("town")),
            ("Mod_Area_list", Value::List(list)),
        ]),
    );
    area(
        &mut src,
        "town",
        "Town",
        4,
        8,
        git(
            vec![door("D_INN", "D_INN_IN", 1, 40.0, 30.0)],
            vec![trigger("T_EAST", "WP_NOWHERE", 78.0, 40.0)],
            vec![waypoint("WP_SHARED", 5.0, 5.0)],
            vec![
                placeable("P_BED", "go_bed", 10.0, 10.0),
                placeable("P_WELL", "go_any", 20.0, 20.0),
                placeable("P_SIGN", "say_hi", 30.0, 20.0),
            ],
        ),
    );
    area(
        &mut src,
        "inn",
        "The Inn",
        1,
        4,
        git(
            vec![door("D_INN_IN", "D_INN", 1, 20.0, 2.0)],
            vec![trigger("T_STAIR", "WP_SHARED", 30.0, 30.0)],
            vec![waypoint("WP_SHARED", 35.0, 35.0), waypoint("WP_INN_BED", 12.0, 14.0)],
            vec![],
        ),
    );
    src.nss("go_bed", "void main() { AssignCommand(GetLastUsedBy(), ActionJumpToObject(GetWaypointByTag(\"WP_INN_BED\"))); }");
    src.nss(
        "go_any",
        "void main() { JumpToObject(GetObjectByTag(GetLocalString(OBJECT_SELF, \"dest\"))); }",
    );
    src.nss("say_hi", "void main() { SpeakString(\"WP_INN_BED\"); }");
    src
}

fn link<'a>(g: &'a Graph, tag: &str) -> &'a Link {
    g.links.iter().find(|l| l.tag == tag).unwrap_or_else(|| panic!("no link {tag}"))
}

#[test]
fn areas_are_read_in_the_module_s_order() {
    let g = Graph::read(&authored()).unwrap();
    assert_eq!(
        (g.name.as_str(), g.tag.as_str(), g.entry.as_str()),
        ("Test Vale", "TESTVALE", "town")
    );
    let names: Vec<_> = g.areas.iter().map(|a| (a.resref.as_str(), a.name.as_str())).collect();
    assert_eq!(names, [("town", "Town"), ("inn", "The Inn")]);
    let inn = g.area("inn").unwrap();
    assert!(inn.interior && !inn.natural && inn.width == 4 && inn.tileset == "tms01");
    assert!(g.area("town").unwrap().natural);
    assert_eq!(g.unread.get("ghost").map(String::as_str), Some("no are"), "listed, no files");
}

#[test]
fn doors_lead_each_way_and_a_missing_tag_dangles() {
    let g = Graph::read(&authored()).unwrap();
    let out = link(&g, "D_INN");
    assert_eq!((out.grade, out.to_area.as_deref()), (Grade::Static, Some("inn")));
    assert_eq!((out.x, out.y, out.to_x, out.to_y), (40.0, 30.0, Some(20.0), Some(2.0)));
    assert_eq!(link(&g, "D_INN_IN").to_area.as_deref(), Some("town"));
    let east = link(&g, "T_EAST");
    assert_eq!((east.grade, east.kind, east.to_area.as_ref()), (Grade::Dangling, "trigger", None));
    assert_eq!((east.x, east.y), (79.0, 42.0), "a trigger is placed at its outline's center");
}

#[test]
fn a_shared_tag_leads_to_the_object_loaded_last() {
    let g = Graph::read(&authored()).unwrap();
    let stair = link(&g, "T_STAIR");
    assert_eq!(stair.to_area.as_deref(), Some("inn"), "inn is later in the module's list");
    assert_eq!((stair.to_x, stair.to_y), (Some(35.0), Some(35.0)));
    assert_eq!(stair.candidates, ["inn", "town"]);
    assert_eq!(g.counts.shared_tags, 1);
}

#[test]
fn scripted_jumps_are_graded() {
    let g = Graph::read(&authored()).unwrap();
    let bed = link(&g, "P_BED");
    assert_eq!((bed.grade, bed.to_area.as_deref()), (Grade::Guessed, Some("inn")));
    assert_eq!((bed.script.as_deref(), bed.to.as_deref()), (Some("go_bed"), Some("WP_INN_BED")));
    let well = link(&g, "P_WELL");
    assert_eq!((well.grade, well.to_area.as_ref()), (Grade::Unknown, None));
    assert!(g.links.iter().all(|l| l.tag != "P_SIGN"), "a script with no jump is no link");
}

#[test]
fn counts_and_json_are_stable() {
    let g = Graph::read(&authored()).unwrap();
    let c = &g.counts;
    assert_eq!(
        (
            c.areas,
            c.exteriors,
            c.static_doors,
            c.static_triggers,
            c.dangling,
            c.guessed,
            c.unknown,
            c.unlinked
        ),
        (2, 1, 2, 1, 1, 1, 1, 0)
    );
    let json = g.to_json();
    assert_eq!(json, Graph::read(&authored()).unwrap().to_json(), "the same bytes");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["links"][0]["grade"], "static");
    assert!(v["links"][0].get("script").is_none(), "empty fields left out");
}

#[test]
fn a_module_without_its_info_or_with_garbage_is_an_error() {
    assert!(matches!(Graph::read(&Authored::default()), Err(MapError::NoInfo)));
    let mut src = authored();
    src.0.insert(key("module", ResType::IFO), b"not a gff".to_vec());
    assert!(matches!(Graph::read(&src), Err(MapError::BadInfo(_))));
    let mut src = authored();
    src.0.insert(key("inn", ResType::GIT), vec![0xff; 7]);
    let g = Graph::read(&src).unwrap();
    assert!(g.unread.contains_key("inn") && g.area("inn").is_none());
    assert_eq!(link(&g, "D_INN").grade, Grade::Dangling, "its door leads nowhere the game loads");
}
