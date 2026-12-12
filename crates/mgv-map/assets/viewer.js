// The module map's viewer. ModuleMap.mount(element, data, options): data is
// graph.js's window.MODULE_MAP (graph.json and the pictures' levels),
// options.base is the bundle's folder ("" beside the page), options.hash
// keeps the view in location.hash.
// No fetch, no modules: it runs from file:// as it does from a web server.
(function () {
  "use strict";
  var OSD = window.OpenSeadragon;
  var METERS = 10; // meters a tile
  var h = function (tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  };
  var svg = function (tag, attrs) {
    var e = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (var k in attrs) e.setAttribute(k, attrs[k]);
    return e;
  };
  var KIND = { door: "Door", trigger: "Trigger", placeable: "Placeable", manual: "Manual link" };

  // graph.json's shape (areas, a flat list of links with the area each is
  // in, the layout, the pictures) as the page works with it: an area
  // holds its links, in tiles from the picture's top left corner.
  function normalize(D) {
    var place = {};
    ((D.layout && D.layout.areas) || []).forEach(function (p) { place[p.resref] = p; });
    var pics = D.pictures || {};
    var A = {}, names = [], unlinked = [];
    D.areas.forEach(function (a) {
      var p = place[a.resref] || { role: "unlinked" };
      var pic = pics[a.resref];
      var drawn = (p.role === "sheet" || p.role === "page") && pic && pic.levels && pic.levels.length;
      if (!drawn) {
        var why = p.role === "skipped" ? "left out by the layout file" : p.role === "unlinked" ? "no links, not drawn" : "not drawn";
        unlinked.push({ resref: a.resref, name: a.name, why: why });
        return;
      }
      var onSheet = p.role === "sheet" && p.at;
      A[a.resref] = {
        name: a.name, tag: a.tag, w: a.width, h: a.height, tileset: a.tileset, natural: a.natural,
        kind: onSheet ? "exterior" : a.underground ? "underground" : "interior",
        pic: pic, links: [],
      };
      if (onSheet) { A[a.resref].x = p.at[0]; A[a.resref].y = p.at[1]; }
      names.push(a.resref);
    });
    var fits = {};
    ((D.layout && D.layout.lines) || []).forEach(function (ln) { fits[ln.link] = ln.fits; });
    (D.links || []).forEach(function (l, i) {
      var a = A[l.area];
      if (!a) return;
      if (l.grade === "guessed" && l.to_area === l.area) return; // a script's own business (a trap, a cutscene)
      var dest = l.to_area ? A[l.to_area] : null;
      var k = {
        index: i, kind: l.kind, grade: l.grade, tag: l.tag,
        x: l.x / METERS, y: a.h - l.y / METERS,
        target: l.to, script: l.script, leaves: l.leaves_module, candidates: l.candidates,
      };
      if (dest) {
        k.to = l.to_area;
        k.tx = l.to_x !== undefined ? l.to_x / METERS : dest.w / 2;
        k.ty = l.to_y !== undefined ? dest.h - l.to_y / METERS : dest.h / 2;
        k.fits = fits[i] === true;
      } else if (l.to_area) {
        k.offMap = l.to_area; // its area is left out or has no picture
      }
      a.links.push(k);
    });
    var L = D.layout || {};
    return {
      name: D.name, entry: D.entry, A: A, names: names, unlinked: unlinked,
      sheet: { w: L.width || 0, h: L.height || 0 },
      onSheet: names.filter(function (r) { return A[r].x !== undefined; }).length,
    };
  }

  // The graph view's layout: sheet areas where they lie, the rest relaxed
  // around them. The same input gives the same picture.
  function graphLayout(M) {
    var A = M.A, names = M.names;
    var pair = {};
    names.forEach(function (r) {
      A[r].links.forEach(function (l) {
        if (!l.to || l.to === r) return;
        var k = [r, l.to].sort().join("|");
        var p = pair[k] || (pair[k] = { a: k.split("|")[0], b: k.split("|")[1], n: 0, guessed: true });
        p.n++;
        if (l.grade === "static" || l.grade === "manual") p.guessed = false;
      });
    });
    var pairs = Object.keys(pair).map(function (k) { return pair[k]; });
    var pos = {};
    names.forEach(function (r) {
      if (A[r].x !== undefined) pos[r] = { x: A[r].x + A[r].w / 2, y: A[r].y + A[r].h / 2, pin: true };
    });
    var any = function () { return names.some(function (n) { return pos[n]; }); };
    var grew = true;
    for (var ring = 0; grew; ring++) {
      grew = false;
      names.forEach(function (r) {
        if (pos[r]) return;
        var p = pairs.filter(function (q) { return (q.a === r && pos[q.b]) || (q.b === r && pos[q.a]); })[0];
        if (!p && any()) return;
        var from = p ? pos[p.a === r ? p.b : p.a] : { x: M.sheet.w / 2, y: M.sheet.h + 6 };
        var turn = (Object.keys(pos).length * 2.399963) % (2 * Math.PI); // the golden angle: spread, the same each run
        pos[r] = { x: from.x + 5 * Math.cos(turn), y: from.y + 5 * Math.sin(turn) };
        grew = true;
      });
    }
    names.forEach(function (r) { if (!pos[r]) pos[r] = { x: M.sheet.w / 2, y: M.sheet.h + 8 }; });
    for (var it = 0; it < 400; it++) {
      var f = {};
      names.forEach(function (r) { f[r] = [0, 0]; });
      names.forEach(function (a) {
        names.forEach(function (b) {
          if (a === b) return;
          var dx = pos[a].x - pos[b].x, dy = pos[a].y - pos[b].y;
          var d2 = Math.max(dx * dx + dy * dy, 0.25);
          var reach = pos[b].pin ? Math.max(A[b].w, A[b].h) / 2 + 3 : 3;
          var k = (reach * reach) / d2;
          f[a][0] += (dx / Math.sqrt(d2)) * k;
          f[a][1] += (dy / Math.sqrt(d2)) * k;
        });
      });
      pairs.forEach(function (p) {
        var dx = pos[p.b].x - pos[p.a].x, dy = pos[p.b].y - pos[p.a].y;
        var d = Math.hypot(dx, dy) || 1;
        var rest = (pos[p.a].pin ? Math.max(A[p.a].w, A[p.a].h) / 2 : 0) + (pos[p.b].pin ? Math.max(A[p.b].w, A[p.b].h) / 2 : 0) + 4;
        var k = (d - rest) * 0.08;
        f[p.a][0] += (dx / d) * k;
        f[p.a][1] += (dy / d) * k;
        f[p.b][0] -= (dx / d) * k;
        f[p.b][1] -= (dy / d) * k;
      });
      names.forEach(function (r) {
        if (pos[r].pin) return;
        var m = Math.min(1, 1.5 / (Math.hypot(f[r][0], f[r][1]) || 1));
        pos[r].x += f[r][0] * m;
        pos[r].y += f[r][1] * m;
      });
    }
    return { pairs: pairs, pos: pos };
  }

  // What OpenSeadragon is given for an area's picture: its levels as
  // files, or, where the picture is cut, a tile source of our own.
  function tileSource(a, base) {
    var levels = a.pic.levels; // the full size first
    if (levels[0].tiles) {
      var n = levels.length;
      return {
        width: a.pic.width, height: a.pic.height, tileSize: levels[0].tiles.size,
        tileOverlap: 0, minLevel: 0, maxLevel: n - 1,
        // OpenSeadragon's level n - 1 is the full size, each below it half the size above.
        getTileUrl: function (level, x, y) {
          var t = levels[n - 1 - level].tiles;
          return base + t.files[y * t.cols + x];
        },
      };
    }
    return {
      type: "legacy-image-pyramid",
      levels: levels.slice().reverse().map(function (l) { return { url: base + l.file, width: l.width, height: l.height }; }),
    };
  }

  function mount(root, data, options) {
    options = options || {};
    var base = options.base || "";
    var M = normalize(data);
    var A = M.A;
    var names = M.names;
    var label = function (r) { return A[r] ? A[r].name || r : r; };
    var onSheet = function (r) { return A[r] && A[r].x !== undefined; };
    var state = { view: "sheet" };
    var past = [];

    root.classList.add("mm");
    var bar = root.appendChild(h("div", "mm-bar"));
    var back = bar.appendChild(h("button", "mm-btn mm-back", "←"));
    back.type = "button";
    back.setAttribute("aria-label", "Back");
    var title = bar.appendChild(h("div", "mm-title"));
    var tabs = bar.appendChild(h("div", "mm-tabs"));
    var tabSheet = tabs.appendChild(h("button", "mm-btn", "Sheet"));
    var tabGraph = tabs.appendChild(h("button", "mm-btn", "Graph"));
    tabSheet.type = tabGraph.type = "button";
    var find = bar.appendChild(h("input", "mm-find"));
    find.type = "search";
    find.id = "mm-find";
    find.placeholder = "Find an area…";
    find.setAttribute("aria-label", "Find an area by name, tag, or resource name");
    var stage = root.appendChild(h("div", "mm-stage"));
    var osdEl = stage.appendChild(h("div", "mm-osd"));
    var graphEl = stage.appendChild(h("div", "mm-graph"));
    var results = stage.appendChild(h("div", "mm-results"));
    var toast = stage.appendChild(h("div", "mm-toast"));
    graphEl.hidden = results.hidden = toast.hidden = true;
    var legend = root.appendChild(h("div", "mm-legend"));
    [["mm-m to-sheet", "To an exterior"], ["mm-m to-page", "To an interior"], ["mm-m same", "Inside the area"],
      ["mm-m to-page guessed", "Guessed from a script"], ["mm-m bad dangling", "Leads nowhere"],
      ["mm-m bad unknown", "A script jumps, target unknown"], ["mm-m manual", "Added by the layout file"]].forEach(function (l) {
      var item = legend.appendChild(h("span", "mm-key"));
      item.appendChild(h("i", l[0]));
      item.appendChild(document.createTextNode(l[1]));
    });
    legend.appendChild(h("span", "mm-key mm-key-text", "Dashed line: the two exteriors do not lie as the door says"));
    // The graph's own key: its nodes are areas, not markers.
    var graphKey = root.appendChild(h("div", "mm-legend"));
    [["mm-n exterior", "An exterior (on the sheet)"], ["mm-n", "An interior"], ["mm-n underground", "Underground"]].forEach(function (l) {
      var item = graphKey.appendChild(h("span", "mm-key"));
      item.appendChild(h("i", l[0]));
      item.appendChild(document.createTextNode(l[1]));
    });
    graphKey.appendChild(h("span", "mm-key mm-key-text", "A number: the links between the two. Dashed: guessed from a script"));
    graphKey.hidden = true;
    var list = root.appendChild(h("div", "mm-links"));

    if (!names.length) {
      stage.appendChild(h("p", "mm-none", "This bundle has no pictures: run mgv map without --png-only and --graph-only."));
      return { go: function () {}, viewer: null };
    }

    var viewer = OSD({
      element: osdEl,
      drawer: "canvas", // (Chosen for file://, where it is checked; the WebGL drawer was not tried there.)
      showNavigationControl: false,
      visibilityRatio: 0.3,
      minZoomImageRatio: 0.4,
      maxZoomPixelRatio: 4,
      animationTime: 0.5,
      gestureSettingsTouch: { pinchRotate: false, flickEnabled: true },
      gestureSettingsMouse: { clickToZoom: false },
    });

    // Far out, the markers are small, so that they do not hide the map.
    viewer.addHandler("zoom", function () {
      var perTile = viewer.viewport.getZoom(true) * viewer.viewport.getContainerSize().x;
      osdEl.classList.toggle("mm-far", perTile < 14);
    });

    function press(el, fn) {
      var last = 0;
      var once = function (e) {
        var now = Date.now();
        if (now - last < 350) return;
        last = now;
        if (e && e.stopPropagation) e.stopPropagation();
        fn();
      };
      el.addEventListener("click", once);
      // (OpenSeadragon takes pointer events over its canvas: an overlay hears them through a tracker.)
      new OSD.MouseTracker({ element: el, clickHandler: function (ev) { if (ev.quick !== false) once(); } });
    }

    // A marker's look says how sure the map is (the grade) and where it leads:
    // full color by the kind of destination (an exterior on the sheet, an
    // interior's page), hatched where a script's text was guessed from, red
    // where nothing is known, violet where the builder added the link.
    function marker(a, l) {
      var cls = "mm-m ";
      if (l.grade === "dangling") cls += "bad dangling";
      else if (l.grade === "unknown") cls += "bad unknown";
      else if (!l.to) cls += "bad dangling";
      else if (l.grade === "manual") cls += "manual " + (onSheet(l.to) ? "to-sheet" : "to-page");
      else if (l.to === a) cls += "same";
      else cls += (onSheet(l.to) ? "to-sheet" : "to-page") + (l.grade === "guessed" ? " guessed" : "");
      if (l.kind === "trigger") cls += " trigger";
      var b = h("button", cls);
      b.type = "button";
      b.title = describe(a, l);
      b.setAttribute("aria-label", b.title);
      press(b, function () { follow(a, l); });
      return b;
    }
    function describe(a, l) {
      var what = (KIND[l.kind] || "Link") + " " + (l.tag || "(no tag)");
      if (l.grade === "dangling") return what + ": LinkedTo names " + l.target + ", which no door or waypoint has";
      if (l.grade === "unknown") return what + ": the script " + l.script + " jumps" + (l.leaves ? " to another module (" + l.leaves + ")" : ", and its text does not say where");
      if (l.offMap) return what + " → " + l.offMap + ", which is not on the map";
      return what + " → " + label(l.to) + (l.grade === "guessed" ? " (guessed from the script " + l.script + ")" : "");
    }
    function follow(a, l) {
      if (!l.to) return say(describe(a, l));
      go({ view: "area", area: l.to, at: [l.tx, l.ty], from: a, via: l });
    }
    function say(text) {
      toast.textContent = text;
      toast.hidden = false;
      clearTimeout(say.t);
      say.t = setTimeout(function () { toast.hidden = true; }, 5000);
    }

    function addArea(r, x, y, done) {
      var a = A[r];
      viewer.addTiledImage({
        tileSource: tileSource(a, base),
        x: x, y: y, width: a.w, success: done, error: done,
      });
      a.links.forEach(function (l) {
        viewer.addOverlay({ element: marker(r, l), location: new OSD.Point(x + l.x, y + l.y), placement: OSD.Placement.CENTER });
      });
    }
    function ping(x, y) {
      var p = h("div", "mm-ping");
      viewer.addOverlay({ element: p, location: new OSD.Point(x, y), placement: OSD.Placement.CENTER });
    }
    function clear() {
      viewer.world.removeAll();
      viewer.clearOverlays();
    }
    var shown = null; // what the viewer holds: "sheet" or an area's name

    function showSheet(s) {
      var after = function () {
        var r = s.area ? A[s.area] : null;
        var box = r ? new OSD.Rect(r.x - 1, r.y - 1, r.w + 2, r.h + 2) : new OSD.Rect(-1, -1, M.sheet.w + 2, M.sheet.h + 2);
        if (s.at && r) {
          var reach = Math.min(6, Math.max(r.w, r.h));
          box = new OSD.Rect(r.x + s.at[0] - reach, r.y + s.at[1] - reach, reach * 2, reach * 2);
        }
        viewer.viewport.fitBounds(box, shown !== "sheet");
        shown = "sheet";
        [].slice.call(osdEl.querySelectorAll(".mm-ping")).forEach(function (p) { viewer.removeOverlay(p); });
        if (s.at && r) ping(r.x + s.at[0], r.y + s.at[1]);
      };
      if (shown === "sheet") return after();
      clear();
      var left = 0;
      names.filter(onSheet).forEach(function (r) {
        left++;
        addArea(r, A[r].x, A[r].y, function () { if (!--left) after(); });
        var tag = h("button", "mm-area-name", A[r].name || r);
        tag.type = "button";
        press(tag, function () { go({ view: "area", area: r }); });
        viewer.addOverlay({ element: tag, location: new OSD.Point(A[r].x, A[r].y), placement: OSD.Placement.BOTTOM_LEFT });
      });
      // The transitions between the sheet's areas, as lines: whole where the
      // two areas lie side by side as the transition says, dashed where not.
      var lines = svg("svg", { viewBox: "0 0 " + M.sheet.w + " " + M.sheet.h, preserveAspectRatio: "none", class: "mm-lines" });
      names.filter(onSheet).forEach(function (r) {
        A[r].links.forEach(function (l) {
          if (!l.to || l.to === r || !onSheet(l.to)) return;
          lines.appendChild(svg("line", { x1: A[r].x + l.x, y1: A[r].y + l.y, x2: A[l.to].x + l.tx, y2: A[l.to].y + l.ty, class: l.fits ? "fit" : "bent" }));
        });
      });
      viewer.addOverlay({ element: lines, location: new OSD.Rect(0, 0, M.sheet.w, M.sheet.h) });
    }
    function showPage(s) {
      var a = A[s.area];
      var after = function () {
        viewer.viewport.fitBounds(new OSD.Rect(-0.5, -0.5, a.w + 1, a.h + 1), true);
        if (s.at) ping(s.at[0], s.at[1]);
      };
      clear();
      shown = s.area;
      addArea(s.area, 0, 0, after);
    }

    var relaxed = null;
    function showGraph() {
      if (graphEl.firstChild) return;
      relaxed = relaxed || graphLayout(M);
      var pos = relaxed.pos;
      var xs = names.map(function (r) { return pos[r].x; }), ys = names.map(function (r) { return pos[r].y; });
      var x0 = Math.min.apply(null, xs) - 12, y0 = Math.min.apply(null, ys) - 12;
      var w = Math.max.apply(null, xs) + 12 - x0, hh = Math.max.apply(null, ys) + 12 - y0;
      var g = svg("svg", { viewBox: [x0, y0, w, hh].join(" "), class: "mm-graph-svg", role: "img", "aria-label": "Which areas link to which" });
      g.style.width = Math.max(100, w * 9) + "px";
      relaxed.pairs.forEach(function (p) {
        var a = pos[p.a], b = pos[p.b];
        g.appendChild(svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: "edge" + (p.guessed ? " guessed" : ""), "stroke-width": 0.18 + 0.14 * Math.min(p.n, 6) }));
        if (p.n > 1) {
          var t = g.appendChild(svg("text", { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 + 0.5, class: "count" }));
          t.textContent = p.n;
        }
      });
      names.forEach(function (r) {
        var a = A[r], p = pos[r];
        var n = g.appendChild(svg("g", { class: "node " + a.kind, tabindex: 0, role: "link" }));
        if (onSheet(r)) n.appendChild(svg("rect", { x: p.x - a.w / 2, y: p.y - a.h / 2, width: a.w, height: a.h, rx: 0.6 }));
        else n.appendChild(svg("circle", { cx: p.x, cy: p.y, r: 1.5 }));
        var t = n.appendChild(svg("text", { x: p.x, y: onSheet(r) ? p.y + 0.5 : p.y + 3.2 }));
        t.textContent = a.name || r;
        n.appendChild(svg("title", {})).textContent = (a.name || r) + " (" + r + ")";
        var open = function () { go({ view: "area", area: r }); };
        n.addEventListener("click", open);
        n.addEventListener("keydown", function (e) { if (e.key === "Enter") open(); });
      });
      graphEl.appendChild(g);
    }

    function linkList(s) {
      list.textContent = "";
      if (s.view !== "area") return;
      var a = A[s.area];
      var out = {}, back = {}, loose = [];
      a.links.forEach(function (l) {
        if (l.to && l.to !== s.area) (out[l.to] = out[l.to] || []).push(l);
        else if (!l.to) loose.push(l);
      });
      names.forEach(function (r) { A[r].links.forEach(function (l) { if (l.to === s.area && r !== s.area) back[r] = (back[r] || 0) + 1; }); });
      var all = Object.keys(out).concat(Object.keys(back).filter(function (r) { return !out[r]; }));
      list.appendChild(h("h3", "", "Links of " + (a.name || s.area)));
      if (!all.length && !loose.length) list.appendChild(h("p", "", "No links to other areas."));
      var ul = list.appendChild(h("ul"));
      all.sort(function (p, q) { return label(p).localeCompare(label(q)); }).forEach(function (r) {
        var li = ul.appendChild(h("li"));
        var b = li.appendChild(h("button", "mm-linkrow"));
        b.type = "button";
        b.appendChild(h("span", "mm-dot " + A[r].kind));
        b.appendChild(h("span", "mm-linkname", label(r)));
        var n = (out[r] || []).length, m = back[r] || 0;
        var guessed = n && out[r].every(function (l) { return l.grade === "guessed"; });
        b.appendChild(h("span", "mm-count", (n ? n + " out" : "no way out") + ", " + (m ? m + " back" : "no way back") + (guessed ? ", guessed" : "")));
        b.addEventListener("click", function () { var l = (out[r] || [])[0]; l ? follow(s.area, l) : go({ view: "area", area: r }); });
      });
      // The ways out that lead nowhere the map knows, with the script that jumps.
      if (loose.length) {
        list.appendChild(h("h3", "", "Without a known destination"));
        var ol = list.appendChild(h("ul"));
        loose.forEach(function (l) {
          var li = ol.appendChild(h("li"));
          var b = li.appendChild(h("button", "mm-linkrow"));
          b.type = "button";
          b.appendChild(h("span", "mm-dot bad"));
          b.appendChild(h("span", "mm-linkname", describe(s.area, l)));
          b.addEventListener("click", function () { go({ view: "area", area: s.area, at: [l.x, l.y] }); });
        });
      }
    }

    function render() {
      var s = state;
      results.hidden = true;
      var graph = s.view === "graph";
      graphEl.hidden = !graph;
      osdEl.style.visibility = graph ? "hidden" : "";
      legend.hidden = graph;
      graphKey.hidden = !graph;
      tabSheet.setAttribute("aria-pressed", s.view === "sheet" || (s.view === "area" && onSheet(s.area)));
      tabGraph.setAttribute("aria-pressed", graph);
      back.disabled = !past.length;
      title.textContent = "";
      if (graph) {
        showGraph();
        title.appendChild(h("b", "", "Area graph"));
        title.appendChild(h("span", "mm-sub", names.length + " areas, " + relaxed.pairs.length + " linked pairs"));
      } else if (s.view === "area" && !onSheet(s.area)) {
        var a = A[s.area];
        title.appendChild(h("b", "", a.name || s.area));
        title.appendChild(h("span", "mm-chip " + a.kind, a.kind));
        title.appendChild(h("span", "mm-sub", s.area + " · " + a.w + "×" + a.h + " tiles"));
        showPage(s);
      } else {
        var r = s.view === "area" ? A[s.area] : null;
        title.appendChild(h("b", "", r ? r.name || s.area : "Exteriors"));
        title.appendChild(h("span", "mm-chip exterior", r ? "exterior" : "sheet"));
        title.appendChild(h("span", "mm-sub", r ? s.area + " · " + r.w + "×" + r.h + " tiles" : M.onSheet + " areas on one sheet"));
        showSheet(s);
      }
      linkList(s);
      if (s.from) say("Arrived from " + label(s.from) + (s.via.tag ? " through " + s.via.tag : "") + ". ← goes back.");
      else toast.hidden = true;
      writeHash(s);
    }
    function go(next) {
      past.push(state);
      state = next;
      render();
    }
    back.addEventListener("click", function () { if (past.length) { state = past.pop(); state = { view: state.view, area: state.area, at: state.at }; render(); } });
    tabSheet.addEventListener("click", function () { go({ view: "sheet" }); });
    tabGraph.addEventListener("click", function () { go({ view: "graph" }); });
    find.addEventListener("input", function () {
      var q = find.value.trim().toLowerCase();
      results.textContent = "";
      results.hidden = !q;
      if (!q) return;
      var hits = names.filter(function (r) { return (r + " " + A[r].name + " " + A[r].tag).toLowerCase().indexOf(q) >= 0; });
      hits.slice(0, 30).forEach(function (r) {
        var b = results.appendChild(h("button", "mm-linkrow"));
        b.type = "button";
        b.appendChild(h("span", "mm-dot " + A[r].kind));
        b.appendChild(h("span", "mm-linkname", A[r].name || r));
        b.appendChild(h("span", "mm-count", r + " · tag " + A[r].tag));
        b.addEventListener("click", function () { find.value = ""; go({ view: "area", area: r }); });
      });
      M.unlinked.filter(function (u) { return (u.resref + " " + u.name).toLowerCase().indexOf(q) >= 0; }).forEach(function (u) {
        results.appendChild(h("p", "mm-none", (u.name || u.resref) + " (" + u.resref + "): " + u.why));
      });
      if (!results.firstChild) results.appendChild(h("p", "mm-none", "No area matches."));
    });

    // With options.hash the address names the view (#a=RESREF, #graph,
    // #sheet): a link opens it, and the browser's Back and Forward move
    // between the views. The page keeps its own history as well: where a
    // host refuses the address (a claude.ai artifact lets only a plain
    // #name through), the page still works, and the hash is only a mirror.
    var hashOK = !!options.hash;
    function fromHash() {
      var m = /^#a=([\w-]+)$/.exec(location.hash);
      if (m && A[m[1]]) return { view: "area", area: m[1] };
      if (location.hash === "#graph") return { view: "graph" };
      var plain = /^#([\w-]+)$/.exec(location.hash);
      if (plain && A[plain[1]]) return { view: "area", area: plain[1] };
      return { view: "sheet" };
    }
    function writeHash(s) {
      if (!hashOK) return;
      var forms = ["#" + (s.view === "area" ? "a=" + s.area : s.view)];
      if (s.view === "area") forms.push("#" + s.area);
      if (forms.indexOf(location.hash) >= 0 || (s.view === "sheet" && !location.hash)) return;
      for (var i = 0; i < forms.length; i++) {
        try { location.hash = forms[i]; } catch (e) { continue; }
        if (location.hash === forms[i]) return;
      }
      hashOK = false; // refused: stop trying
    }
    if (options.hash) {
      state = fromHash();
      window.addEventListener("hashchange", function () {
        var s = fromHash();
        if (s.view === state.view && s.area === state.area) return;
        past.push(state);
        state = s;
        render();
      });
    }
    render();
    return { go: go, viewer: viewer };
  }
  window.ModuleMap = { mount: mount, normalize: normalize, graphLayout: graphLayout, tileSource: tileSource };
})();
