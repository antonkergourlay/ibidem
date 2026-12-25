// Theme button of the site header, loaded by every page (home pages, documentation pages and
// hubs, 404 page). The inline script in the <head> of each page has already set data-theme on
// <html> before the first paint: the stored choice, or else the system preference. Pressing the
// button switches to the other theme and stores that choice for every page of the site; there is
// no way back to "follow the system" other than clearing the site data. While nothing is stored,
// the page follows changes of the system preference.
(function () {
  var KEY = "mbox-viewer-theme";
  var COLORS = { light: "#efebec", dark: "#1d1520" };
  var root = document.documentElement;
  var button = document.querySelector(".theme-toggle");
  if (!button || !root.hasAttribute("data-theme")) return;

  function current() {
    return root.getAttribute("data-theme") === "dark" ? "dark" : "light";
  }

  function stored() {
    try {
      var t = localStorage.getItem(KEY);
      return t === "light" || t === "dark" ? t : null;
    } catch (e) {
      return null;
    }
  }

  // The label says what pressing does; the strings come from the page, in its language.
  function updateLabel() {
    var next = current() === "dark" ? "light" : "dark";
    button.setAttribute("aria-label", button.getAttribute("data-label-" + next));
  }

  function show(theme) {
    root.setAttribute("data-theme", theme);
    updateLabel();
  }

  button.addEventListener("click", function () {
    var theme = current() === "dark" ? "light" : "dark";
    try { localStorage.setItem(KEY, theme); } catch (e) { /* the switch still applies to this page */ }
    var metas = document.querySelectorAll('meta[name="theme-color"]');
    for (var i = 0; i < metas.length; i++) metas[i].setAttribute("content", COLORS[theme]);
    show(theme);
  });

  var media = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)");
  if (media && media.addEventListener) {
    media.addEventListener("change", function () {
      if (!stored()) show(media.matches ? "dark" : "light");
    });
  }

  updateLabel();
})();
