// Documentation pages: opens and closes the sidebar under 960 px wide (the menu button), on
// wider screens scrolls the sidebar so the current page link is visible, and opens every FAQ
// answer while the page is printed.
// Copied to site/docs/docs.js by scripts/build-docs.cjs.
(function () {
  var button = document.querySelector(".doc-menu-btn");
  var sidebar = document.getElementById("doc-sidebar");
  if (!button || !sidebar) return;

  // On desktop the sticky sidebar scrolls on its own: bring the current page link into view.
  var cur = sidebar.querySelector('a[aria-current="page"]');
  if (cur && window.matchMedia("(min-width: 960px)").matches) {
    var offset = cur.getBoundingClientRect().top - sidebar.getBoundingClientRect().top + sidebar.scrollTop;
    sidebar.scrollTop = Math.max(0, offset - sidebar.clientHeight / 3);
  }

  function setOpen(open) {
    button.setAttribute("aria-expanded", open ? "true" : "false");
    sidebar.classList.toggle("is-open", open);
  }

  button.addEventListener("click", function () {
    setOpen(button.getAttribute("aria-expanded") !== "true");
  });

  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && button.getAttribute("aria-expanded") === "true") {
      setOpen(false);
      button.focus();
    }
  });
})();

// Printing: open every closed <details> (the FAQ answers) so the printed page is complete, and
// close them again afterwards.
(function () {
  window.addEventListener("beforeprint", function () {
    var all = document.querySelectorAll("details:not([open])");
    for (var i = 0; i < all.length; i++) {
      all[i].setAttribute("open", "");
      all[i].setAttribute("data-print-opened", "");
    }
  });
  window.addEventListener("afterprint", function () {
    var all = document.querySelectorAll("details[data-print-opened]");
    for (var i = 0; i < all.length; i++) {
      all[i].removeAttribute("open");
      all[i].removeAttribute("data-print-opened");
    }
  });
})();
