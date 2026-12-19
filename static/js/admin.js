/* Panel /admin: menu lateral colapsable en movil y selector de imagen de la biblioteca.
   Sin dependencias y sin codigo en linea (la CSP solo permite scripts de este origen). */
(function () {
  "use strict";

  function setMenu(button, open) {
    var nav = document.getElementById(button.getAttribute("aria-controls"));
    if (!nav) return;
    nav.classList.toggle("hidden", !open);
    button.setAttribute("aria-expanded", open ? "true" : "false");
  }

  function setPreview(url) {
    var preview = document.getElementById("image_url_preview");
    if (!preview) return;
    preview.hidden = !url;
    if (url) preview.setAttribute("src", url);
  }

  document.addEventListener("click", function (event) {
    var toggle = event.target.closest("[data-nav-toggle]");
    if (toggle) {
      setMenu(toggle, toggle.getAttribute("aria-expanded") !== "true");
      return;
    }
    var pick = event.target.closest("[data-pick-url]");
    if (pick) {
      var input = document.getElementById("image_url");
      if (input) {
        input.value = pick.getAttribute("data-pick-url");
        // Formularios con texto alternativo propio (carrusel): se completa si esta vacio.
        var alt = document.getElementById("alt_text");
        if (alt && !alt.value.trim()) alt.value = pick.getAttribute("data-pick-alt") || "";
        setPreview(input.value);
        input.focus();
      }
      return;
    }
    var clear = event.target.closest("[data-clear-image]");
    if (clear) {
      var field = document.getElementById("image_url");
      if (field) {
        field.value = "";
        setPreview("");
        field.focus();
      }
    }
  });

  document.addEventListener("input", function (event) {
    if (event.target && event.target.id === "image_url") setPreview(event.target.value.trim());
  });

  document.addEventListener("keydown", function (event) {
    if (event.key !== "Escape") return;
    var toggle = document.querySelector("[data-nav-toggle][aria-expanded='true']");
    if (toggle) {
      setMenu(toggle, false);
      toggle.focus();
    }
  });
})();
