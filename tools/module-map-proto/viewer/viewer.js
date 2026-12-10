// The module map's viewer (prototype). ModuleMap.mount(element, data, options):
// data is graph.js's window.MODULE_MAP; options.base is the bundle's folder
// ("" beside the page), options.hash keeps the view in location.hash.
// No fetch, no modules: it runs from file:// as it does from a web server.
(function () {
  "use strict";
  var OSD = window.OpenSeadragon;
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
  var KIND = { door: "Door", trigger: "Trigger", placeable: "Placeable" };

  function mount(root, data, options) {
    options = options || {};
    var base = options.base || "";
    var A = data.areas;
    var names = Object.keys(A);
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
      ["mm-m to-page guessed", "Guessed from a script"], ["mm-m bad", "No destination found"]].forEach(function (l) {
      var item = legend.appendChild(h("span", "mm-key"));
      item.appendChild(h("i", l[0]));
      item.appendChild(document.createTextNode(l[1]));
    });
    var list = root.appendChild(h("div", "mm-links"));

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

    function marker(a, l) {
      var cls = "mm-m ";
      if (l.grade === "dangling" || l.grade === "unknown") cls += "bad";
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
      var what = KIND[l.kind] + " " + (l.tag || "(no tag)");
      if (l.grade === "dangling") return what + ": LinkedTo names " + l.target + ", which no door or waypoint has";
      if (l.grade === "unknown") return what + ": the script " + l.script + " jumps" + (l.leaves ? " to another module (" + l.leaves + ")" : ", the target is not in its text");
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
        tileSource: { type: "legacy-image-pyramid", levels: a.levels.map(function (l) { return { url: base + l.url, width: l.width, height: l.height }; }) },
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
        var box = r ? new OSD.Rect(r.x - 1, r.y - 1, r.w + 2, r.h + 2) : new OSD.Rect(-1, -1, data.sheet.w + 2, data.sheet.h + 2);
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
      var lines = svg("svg", { viewBox: "0 0 " + data.sheet.w + " " + data.sheet.h, preserveAspectRatio: "none", class: "mm-lines" });
      names.filter(onSheet).forEach(function (r) {
        A[r].links.forEach(function (l) {
          if (!l.to || l.to === r || !onSheet(l.to)) return;
          lines.appendChild(svg("line", { x1: A[r].x + l.x, y1: A[r].y + l.y, x2: A[l.to].x + l.tx, y2: A[l.to].y + l.ty, class: l.fits ? "fit" : "bent" }));
        });
      });
      viewer.addOverlay({ element: lines, location: new OSD.Rect(0, 0, data.sheet.w, data.sheet.h) });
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

    function showGraph() {
      if (graphEl.firstChild) return;
      var xs = names.map(function (r) { return A[r].gx; }), ys = names.map(function (r) { return A[r].gy; });
      var x0 = Math.min.apply(null, xs) - 12, y0 = Math.min.apply(null, ys) - 12;
      var w = Math.max.apply(null, xs) + 12 - x0, hh = Math.max.apply(null, ys) + 12 - y0;
      var g = svg("svg", { viewBox: [x0, y0, w, hh].join(" "), class: "mm-graph-svg", role: "img", "aria-label": "Which areas link to which" });
      g.style.width = Math.max(100, w * 9) + "px";
      data.pairs.forEach(function (p) {
        var a = A[p.a], b = A[p.b];
        g.appendChild(svg("line", { x1: a.gx, y1: a.gy, x2: b.gx, y2: b.gy, class: "edge" + (p.guessed ? " guessed" : ""), "stroke-width": 0.18 + 0.14 * Math.min(p.n, 6) }));
        if (p.n > 1) {
          var t = g.appendChild(svg("text", { x: (a.gx + b.gx) / 2, y: (a.gy + b.gy) / 2 + 0.5, class: "count" }));
          t.textContent = p.n;
        }
      });
      names.forEach(function (r) {
        var a = A[r];
        var n = g.appendChild(svg("g", { class: "node " + a.kind, tabindex: 0, role: "link" }));
        if (onSheet(r)) n.appendChild(svg("rect", { x: a.gx - a.w / 2, y: a.gy - a.h / 2, width: a.w, height: a.h, rx: 0.6 }));
        else n.appendChild(svg("circle", { cx: a.gx, cy: a.gy, r: 1.5 }));
        var t = n.appendChild(svg("text", { x: a.gx, y: onSheet(r) ? a.gy + 0.5 : a.gy + 3.2 }));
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
      var out = {}, back = {};
      a.links.forEach(function (l) { if (l.to && l.to !== s.area) (out[l.to] = out[l.to] || []).push(l); });
      names.forEach(function (r) { A[r].links.forEach(function (l) { if (l.to === s.area && r !== s.area) back[r] = (back[r] || 0) + 1; }); });
      var all = Object.keys(out).concat(Object.keys(back).filter(function (r) { return !out[r]; }));
      list.appendChild(h("h3", "", "Links of " + (a.name || s.area)));
      if (!all.length) list.appendChild(h("p", "", "No links to other areas."));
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
    }

    function render() {
      var s = state;
      results.hidden = true;
      var graph = s.view === "graph";
      graphEl.hidden = !graph;
      osdEl.style.visibility = graph ? "hidden" : "";
      legend.hidden = graph;
      tabSheet.setAttribute("aria-pressed", s.view === "sheet" || (s.view === "area" && onSheet(s.area)));
      tabGraph.setAttribute("aria-pressed", graph);
      back.disabled = !past.length;
      title.textContent = "";
      if (graph) {
        title.appendChild(h("b", "", "Area graph"));
        title.appendChild(h("span", "mm-sub", names.length + " areas, " + data.pairs.length + " linked pairs"));
        showGraph();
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
        title.appendChild(h("span", "mm-sub", r ? s.area + " · " + r.w + "×" + r.h + " tiles" : data.stats.onSheet + " areas on one sheet"));
        showSheet(s);
      }
      linkList(s);
      if (s.from) say("Arrived from " + label(s.from) + (s.via.tag ? " through " + s.via.tag : "") + ". ← goes back.");
      else toast.hidden = true;
      if (options.hash) {
        var want = "#" + (s.view === "area" ? "a=" + s.area : s.view);
        if (location.hash !== want && !(want === "#sheet" && !location.hash)) location.hash = want;
      }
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
      data.unlinked.filter(function (u) { return (u.resref + " " + u.name).toLowerCase().indexOf(q) >= 0; }).forEach(function (u) {
        results.appendChild(h("p", "mm-none", (u.name || u.resref) + " (" + u.resref + "): no links, not drawn"));
      });
      if (!results.firstChild) results.appendChild(h("p", "mm-none", "No area matches."));
    });

    // With options.hash the address names the view (#a=RESREF, #graph,
    // #sheet): a link opens it, and the browser's Back and Forward move
    // between the views.
    function fromHash() {
      var m = /^#a=([\w-]+)$/.exec(location.hash);
      if (m && A[m[1]]) return { view: "area", area: m[1] };
      return { view: location.hash === "#graph" ? "graph" : "sheet" };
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
  window.ModuleMap = { mount: mount };
})();
