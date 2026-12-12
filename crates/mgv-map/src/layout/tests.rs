use super::*;
use crate::{Area, Counts};

fn area(resref: &str, w: u32, h: u32, interior: bool) -> Area {
    Area {
        resref: resref.into(),
        name: resref.into(),
        tag: resref.to_uppercase(),
        tileset: "ttr01".into(),
        width: w,
        height: h,
        interior,
        underground: false,
        natural: false,
    }
}

/// A static door of `from` at (`x`, `y`) meters, leading to (`tx`, `ty`)
/// in `to`.
fn door(from: &str, (x, y): (f32, f32), to: &str, (tx, ty): (f32, f32)) -> Link {
    Link {
        area: from.into(),
        kind: "door",
        index: 0,
        tag: format!("D_{from}_{to}"),
        x,
        y,
        grade: Grade::Static,
        to: Some(format!("D_{to}")),
        to_area: Some(to.into()),
        to_x: Some(tx),
        to_y: Some(ty),
        candidates: Vec::new(),
        script: None,
        leaves_module: None,
    }
}

fn graph(entry: &str, areas: Vec<Area>, links: Vec<Link>) -> Graph {
    let counts = Counts { areas: areas.len(), ..Counts::default() };
    Graph {
        name: "m".into(),
        tag: "M".into(),
        entry: entry.into(),
        areas,
        links,
        unread: BTreeMap::new(),
        counts,
    }
}

fn lay(g: &Graph) -> Layout {
    Layout::new(g, &LayoutFile::default(), None)
}

fn at(l: &Layout, resref: &str) -> [i64; 2] {
    let [x, y] = l.place(resref).unwrap().at.unwrap_or_else(|| panic!("{resref} is on the sheet"));
    [i64::from(x), i64::from(y)]
}

/// An area 10 by 10 tiles beside one 6 by 8 that its transition leads to,
/// on each side: the two ends of the transition are level with each other
/// across the gap, and the line fits.
#[test]
fn an_edge_transition_puts_the_neighbor_beside_it_with_the_ends_level() {
    // (the door in A, the arrival in B, the side)
    let cases = [
        ((98.0, 50.0), (2.0, 30.0), Side::East),
        ((2.0, 50.0), (58.0, 30.0), Side::West),
        ((50.0, 98.0), (30.0, 2.0), Side::North),
        ((50.0, 2.0), (30.0, 78.0), Side::South),
    ];
    for (from, to, side) in cases {
        let g = graph(
            "a",
            vec![area("a", 10, 10, false), area("b", 6, 8, false)],
            vec![door("a", from, "b", to)],
        );
        let l = lay(&g);
        let ([ax, ay], [bx, by]) = (at(&l, "a"), at(&l, "b"));
        // Pixels (tiles, y down) of the door and of its arrival.
        let d = (ax as f64 + from.0 as f64 / 10.0, ay as f64 + 10.0 - from.1 as f64 / 10.0);
        let r = (bx as f64 + to.0 as f64 / 10.0, by as f64 + 8.0 - to.1 as f64 / 10.0);
        match side {
            Side::East => assert_eq!((bx, d.1), (ax + 11, r.1), "{side:?}"),
            Side::West => assert_eq!((bx + 7, d.1), (ax, r.1), "{side:?}"),
            Side::North => assert_eq!((by + 9, d.0), (ay, r.0), "{side:?}"),
            Side::South => assert_eq!((by, d.0), (ay + 11, r.0), "{side:?}"),
        }
        assert_eq!(l.lines.len(), 1);
        assert_eq!((l.lines[0].side, l.lines[0].fits), (Some(side), true), "{side:?}");
        assert_eq!(l.fitting(), (1, 1));
    }
}

#[test]
fn an_area_that_would_lie_on_another_moves_farther_out() {
    // B and C both east of A, at the same height.
    let g = graph(
        "a",
        vec![area("a", 10, 10, false), area("b", 6, 8, false), area("c", 6, 8, false)],
        vec![door("a", (98.0, 50.0), "b", (2.0, 30.0)), door("a", (98.0, 52.0), "c", (2.0, 30.0))],
    );
    let l = lay(&g);
    let (a, b, c) = (at(&l, "a"), at(&l, "b"), at(&l, "c"));
    assert_eq!((b[0], c[0]), (a[0] + 11, b[0] + 7), "C is clear of B by the gap");
    assert_eq!(l.fitting(), (1, 2), "C is not where its door says");
}

#[test]
fn groups_with_no_link_between_them_go_side_by_side_the_largest_first() {
    // Two areas in one group, three in another, listed the small one first.
    let mid = (50.0, 50.0);
    let g = graph(
        "",
        vec![
            area("p", 4, 4, false),
            area("q", 4, 4, false),
            area("r", 5, 5, false),
            area("s", 5, 5, false),
            area("t", 5, 5, false),
        ],
        vec![door("p", (20.0, 20.0), "q", mid), door("r", mid, "s", mid), door("s", mid, "t", mid)],
    );
    let l = lay(&g);
    let right = |names: &[&str]| names.iter().map(|n| at(&l, n)[0] + 5).max().unwrap();
    let left = |names: &[&str]| names.iter().map(|n| at(&l, n)[0]).min().unwrap();
    let big = ["r", "s", "t"];
    assert_eq!(left(&big), 0, "the larger group first");
    assert_eq!(left(&["p", "q"]), right(&big) + 3);
}

#[test]
fn the_entry_area_is_where_the_work_starts() {
    // A and B both lead east to C; each wants the place beside C's west.
    // The first placed has it; the other is pushed out.
    let build = |entry: &str| {
        let g = graph(
            entry,
            vec![area("a", 4, 4, false), area("b", 4, 4, false), area("c", 4, 4, false)],
            vec![
                door("a", (38.0, 20.0), "c", (2.0, 20.0)),
                door("b", (38.0, 20.0), "c", (2.0, 20.0)),
            ],
        );
        lay(&g)
    };
    let (la, lb) = (build("a"), build("b"));
    assert!(at(&la, "b")[0] < at(&la, "a")[0], "A first: B is pushed out");
    assert!(at(&lb, "a")[0] < at(&lb, "b")[0], "B first: A is pushed out");
}

#[test]
fn with_no_exterior_entry_the_largest_area_starts() {
    // A and B (listed first) lead east to the larger C. Started at C, the
    // first neighbor listed (B) is beside it and A is pushed out; started
    // at B, it would be A.
    let g = graph(
        "inn",
        vec![
            area("b", 4, 4, false),
            area("a", 4, 4, false),
            area("c", 8, 8, false),
            area("inn", 3, 3, true),
        ],
        vec![
            door("a", (38.0, 20.0), "c", (2.0, 40.0)),
            door("b", (38.0, 20.0), "c", (2.0, 40.0)),
            door("c", (50.0, 50.0), "inn", (10.0, 10.0)),
        ],
    );
    let l = lay(&g);
    assert!(at(&l, "b")[0] > at(&l, "a")[0], "{:?}", l.areas);
    assert_eq!(l.place("inn").unwrap().role, Role::Page);
}

#[test]
fn areas_with_no_links_are_off_the_sheet_and_listed() {
    let g = graph(
        "a",
        vec![area("a", 4, 4, false), area("b", 4, 4, false), area("lonely", 4, 4, false)],
        vec![
            door("a", (38.0, 20.0), "b", (2.0, 20.0)),
            // A jump inside one area is no way of the map.
            Link { grade: Grade::Guessed, ..door("lonely", (5.0, 5.0), "lonely", (9.0, 9.0)) },
        ],
    );
    let l = lay(&g);
    let lonely = l.place("lonely").unwrap();
    assert_eq!((lonely.role, lonely.at, lonely.scale), (Role::Unlinked, None, None));
    assert_eq!(l.areas.len(), 3, "listed");
    assert_eq!((l.width, l.height), (9, 4));
    // A scripted link nobody can place still makes an area linked.
    let unknown = Link {
        grade: Grade::Unknown,
        to: None,
        to_area: None,
        to_x: None,
        to_y: None,
        ..door("lonely", (5.0, 5.0), "x", (0.0, 0.0))
    };
    let g = graph("a", g.areas.clone(), vec![unknown]);
    assert_eq!(lay(&g).place("lonely").unwrap().role, Role::Sheet);
}

#[test]
fn a_transition_fits_only_where_the_destination_lies_on_its_side() {
    let g = graph(
        "a",
        vec![
            area("a", 10, 10, false),
            area("b", 10, 10, false),
            area("c", 10, 10, false),
            area("d", 10, 10, false),
            area("e", 10, 10, false),
        ],
        vec![
            // Fits: east edge to west edge.
            door("a", (98.0, 50.0), "b", (2.0, 50.0)),
            // Not an edge transition: a door in the middle of the area.
            door("b", (50.0, 50.0), "c", (2.0, 50.0)),
            // It arrives in the middle of the other area.
            door("a", (50.0, 98.0), "d", (50.0, 50.0)),
            // It arrives at the east edge, not the one facing it.
            door("a", (50.0, 2.0), "e", (98.0, 50.0)),
        ],
    );
    let l = lay(&g);
    let fits: Vec<(&str, bool)> = l.lines.iter().map(|x| (x.to.as_str(), x.fits)).collect();
    assert_eq!(fits, [("b", true), ("d", false), ("e", false), ("c", false)]);
}

#[test]
fn a_large_sheet_is_lowered_to_fit_the_png() {
    // Forty areas of 32 tiles in a row: 1,319 tiles across.
    let names: Vec<String> = (0..40).map(|i| format!("z{i:02}")).collect();
    let areas = names.iter().map(|n| area(n, 32, 32, false)).collect();
    let links =
        names.windows(2).map(|w| door(&w[0], (318.0, 160.0), &w[1], (2.0, 160.0))).collect();
    let l = lay(&graph("z00", areas, links));
    assert_eq!((l.width, l.height), (40 * 33 - 1, 32));
    assert!(l.sheet_lowered);
    assert_eq!(l.sheet_scale, 16_384 / l.width);
    assert!(l.sheet_pixels().0 <= MAX_SHEET_SIDE);
    assert_eq!(l.fitting(), (39, 39));
    let small = lay(&graph("a", vec![area("a", 4, 4, false)], vec![]));
    assert!(!small.sheet_lowered);
    assert_eq!(small.sheet_scale, 32, "half of the area scale");
}

#[test]
fn pages_are_drawn_larger_and_kept_under_2048_pixels() {
    assert_eq!(page_scale(64, 8, 8), 96);
    assert_eq!(page_scale(64, 32, 32), 64);
    assert_eq!(page_scale(64, 24, 8), 84);
    assert_eq!(page_scale(4, 10, 10), 6);
    assert_eq!(page_scale(512, 32, 32), 64);
}

fn file(text: &str) -> LayoutFile {
    LayoutFile::parse(text).unwrap()
}

fn village() -> Graph {
    graph(
        "a",
        vec![
            area("a", 10, 10, false),
            area("b", 6, 8, false),
            area("inn", 5, 5, true),
            area("cellar", 4, 4, true),
            area("far", 4, 4, false),
            area("unlinked", 4, 4, false),
        ],
        vec![
            door("a", (98.0, 50.0), "b", (2.0, 30.0)),
            door("a", (50.0, 50.0), "inn", (10.0, 10.0)),
            door("inn", (10.0, 10.0), "a", (50.0, 50.0)),
            door("inn", (30.0, 30.0), "cellar", (10.0, 10.0)),
        ],
    )
}

#[test]
fn the_layout_file_places_areas_and_changes_what_is_a_page() {
    let mut g = village();
    let f = file(
        r#"
scale = 32

[areas.b]
at = [20, 5]

[areas.a]
sheet = false

[areas.inn]
sheet = true
at = [0, 30]

[areas.far]
skip = true
"#,
    );
    f.apply(&mut g).unwrap();
    let l = Layout::new(&g, &f, None);
    assert_eq!(l.scale, 32, "the file's scale");
    assert_eq!(Layout::new(&g, &f, Some(48)).scale, 48, "the command's wins");
    assert_eq!(l.place("b").unwrap().at, Some([20, 5]));
    let a = l.place("a").unwrap();
    assert_eq!((a.role, a.at, a.scale), (Role::Page, None, Some(48)), "an exterior as a page");
    assert_eq!(l.place("inn").unwrap().role, Role::Sheet, "an interior on the sheet");
    assert_eq!(l.place("inn").unwrap().at, Some([0, 30]));
    assert_eq!(l.place("far").unwrap().role, Role::Skipped);
    assert_eq!(l.place("cellar").unwrap().role, Role::Page);
    assert_eq!((l.width, l.height), (26, 35), "the sheet reaches the farthest area");
    assert!(l.lines.iter().all(|x| x.from != "a"), "a page has no line on the sheet");
}

#[test]
fn a_link_from_the_file_is_a_manual_link_that_places_nothing() {
    let mut g = village();
    let before = Layout::new(&g, &LayoutFile::default(), None);
    assert_eq!(before.place("far").unwrap().role, Role::Unlinked);
    let f = file(
        r#"
[[links]]
from = "far:GenericTrigger"
to = "b:WP_GATE"
"#,
    );
    f.apply(&mut g).unwrap();
    assert_eq!(g.counts.manual, 1);
    let l = Layout::new(&g, &f, None);
    assert_eq!(l.place("far").unwrap().role, Role::Sheet, "it has a link now");
    let link = g.links.last().unwrap();
    assert_eq!((link.grade, link.kind), (Grade::Manual, "manual"));
    assert_eq!((link.to_area.as_deref(), link.to.as_deref()), (Some("b"), Some("WP_GATE")));
    let line = l.lines.last().unwrap();
    assert_eq!(
        (line.from.as_str(), line.to.as_str(), line.side, line.fits),
        ("far", "b", None, false)
    );
    assert_eq!(l.fitting(), (1, 2));
}

#[test]
fn a_bad_layout_file_is_an_error_with_its_line() {
    let bad = |text: &str| LayoutFile::parse(text).unwrap_err();
    let e = bad("scale = 64\n\n[areas.a\nat = [1, 2]\n");
    assert_eq!(e.line, Some(3), "{e}");
    let e = bad("scale = 64\n[areas.a]\nat = [1, -2]\n");
    assert_eq!(e.line, Some(2), "{e}");
    assert!(e.message.contains("not below 0"), "{e}");
    let e = bad("[areas.a]\nat = [900000, 5]\n");
    assert!(e.message.contains("past 16384 tiles"), "{e}");
    let e = bad("scale = 9000\n");
    assert_eq!(e.line, Some(1), "{e}");
    let e = bad("[areas.a]\nat = [1, 2]\nskip = true\n");
    assert!(e.message.contains("not on the sheet"), "{e}");
    let e = bad("[areas.a]\nplace = [1, 2]\n");
    assert_eq!(e.line, Some(2), "an unknown key: {e}");
    let e = bad("[areas.a]\nat = \"north\"\n");
    assert_eq!(e.line, Some(2), "{e}");
    let e =
        bad("[[links]]\nfrom = \"a:T\"\nto = \"b\"\n\n[[links]]\nfrom = \"a:T\"\nto = \"b:T\"\n");
    assert_eq!(e.line, Some(1), "a link whose end is not AREA:TAG: {e}");
    assert!(e.to_string().starts_with("line 1: "), "{e}");

    let mut g = village();
    let f = file("[areas.nowhere]\nskip = true\n");
    let e = f.apply(&mut g).unwrap_err();
    assert_eq!(e.line, Some(1), "{e}");
    let f = file("[[links]]\nfrom = \"a:T\"\nto = \"nowhere:T\"\n");
    assert_eq!(f.apply(&mut g).unwrap_err().line, Some(1));
    assert!(g.links.len() == 4, "nothing was added");
    // Never a panic, whatever the text.
    for text in ["", "\u{0}", "[[[", "areas = 3", "links = [1]", "[areas.a]\nat = [1]"] {
        let _ = LayoutFile::parse(text);
    }
}

#[test]
fn the_written_layout_reads_back_as_the_same_layout() {
    let mut g = village();
    let f = file(
        "[areas.inn]\nsheet = true\nat = [0, 30]\n[areas.a]\nsheet = false\n[areas.far]\nskip = true\n\
         [[links]]\nfrom = \"b:T\"\nto = \"inn:T\"\n",
    );
    f.apply(&mut g).unwrap();
    let l = Layout::new(&g, &f, None);
    let text = l.to_toml(&g);
    assert!(text.contains("[areas.inn]\nat = [0, 30]\nsheet = true"), "{text}");
    let back = LayoutFile::parse(&text).unwrap();
    let mut g2 = village();
    back.apply(&mut g2).unwrap();
    assert_eq!(Layout::new(&g2, &back, None), l);
    assert_eq!(Layout::new(&g2, &back, None).to_toml(&g2), text, "the same text again");
}
