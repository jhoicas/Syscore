/* Panel /admin: menu lateral colapsable en movil (crece desde el boton), selector de imagen de la
   biblioteca y micro-interacciones: interruptor que se estira, mantener para confirmar en los botones
   destructivos y boton que se vuelve barra de progreso al subir imagenes.
   Sin dependencias y sin codigo en linea (la CSP solo permite scripts de este origen). */
(function () {
  "use strict";

  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var mobileNav = window.matchMedia("(max-width: 1023px)");
  var HOLD_MS = 1200;

  function animated() { return !reduce && mobileNav.matches; }

  function setMenu(button, open) {
    var nav = document.getElementById(button.getAttribute("aria-controls"));
    if (!nav) return;
    button.setAttribute("aria-expanded", open ? "true" : "false");
    nav.classList.remove("is-opening", "is-closing");
    if (open) {
      nav.classList.remove("hidden");
      if (!animated()) return;
      // Origen horizontal: el centro del boton, para que el menu salga de el.
      var b = button.getBoundingClientRect(), n = nav.getBoundingClientRect();
      nav.style.setProperty("--ox", (b.left + b.width / 2 - n.left).toFixed(1) + "px");
      nav.classList.add("is-opening");
      nav.addEventListener("animationend", function done(e) {
        if (e.target !== nav) return;
        nav.classList.remove("is-opening");
        nav.removeEventListener("animationend", done);
      });
    } else {
      if (!animated() || nav.classList.contains("hidden")) { nav.classList.add("hidden"); return; }
      nav.classList.add("is-closing");
      nav.addEventListener("animationend", function done(e) {
        if (e.target !== nav) return;
        nav.removeEventListener("animationend", done);
        if (button.getAttribute("aria-expanded") !== "true") nav.classList.add("hidden");
        nav.classList.remove("is-closing");
      });
    }
  }

  /* ---------- mantener para confirmar ---------- */
  function startHold(btn) {
    if (btn._hold || btn.disabled) return;
    btn.style.setProperty("--hold-ms", HOLD_MS + "ms");
    btn.classList.remove("is-confirmed");
    btn.classList.add("is-holding");
    btn._hold = window.setTimeout(function () {
      btn._hold = 0;
      btn.classList.remove("is-holding");
      btn.classList.add("is-confirmed");
      var form = btn.closest("form");
      if (form && window.htmx) window.htmx.trigger(form, "hold-confirmed");
    }, HOLD_MS);
  }
  function cancelHold(btn) {
    if (!btn || !btn._hold) return;
    window.clearTimeout(btn._hold);
    btn._hold = 0;
    btn.classList.remove("is-holding"); // la barra se vacia con su transicion corta (input.css)
  }
  function holdTarget(event) {
    return event.target && event.target.closest ? event.target.closest("[data-hold-confirm]") : null;
  }
  document.addEventListener("pointerdown", function (event) {
    var btn = holdTarget(event);
    if (!btn || (event.pointerType === "mouse" && event.button !== 0)) return;
    startHold(btn);
  });
  ["pointerup", "pointercancel"].forEach(function (type) {
    document.addEventListener(type, function () {
      document.querySelectorAll("[data-hold-confirm].is-holding").forEach(cancelHold);
    });
  });
  document.addEventListener("pointerout", function (event) {
    var btn = holdTarget(event);
    if (btn && !btn.contains(event.relatedTarget)) cancelHold(btn);
  });
  document.addEventListener("contextmenu", function (event) { if (holdTarget(event)) event.preventDefault(); });
  document.addEventListener("keydown", function (event) {
    if ((event.key === " " || event.key === "Enter") && holdTarget(event)) {
      event.preventDefault();
      if (!event.repeat) startHold(holdTarget(event));
    }
  });
  document.addEventListener("keyup", function (event) {
    if ((event.key === " " || event.key === "Enter") && holdTarget(event)) cancelHold(holdTarget(event));
  });
  document.addEventListener("focusout", function (event) { cancelHold(holdTarget(event)); });

  /* ---------- boton que se vuelve barra de progreso (avance real de la subida si el navegador lo da) ---------- */
  function progressButton(event) {
    var elt = event.detail && event.detail.elt;
    return elt && elt.querySelector ? elt.querySelector("[data-progress]") : null;
  }
  function setProgress(btn, p) {
    btn._p = Math.max(btn._p || 0, Math.min(1, p));
    btn.style.setProperty("--progress", btn._p.toFixed(3));
  }
  document.addEventListener("htmx:beforeRequest", function (event) {
    var btn = progressButton(event);
    if (!btn) return;
    btn._p = 0;
    btn._real = false;
    btn.classList.add("is-progress");
    btn.closest("form").setAttribute("aria-busy", "true");
    setProgress(btn, 0.04);
    if (reduce) return;
    (function creep() {
      if (!btn.classList.contains("is-progress") || btn._real || btn._p >= 0.9) return;
      setProgress(btn, btn._p + (0.9 - btn._p) * 0.008);
      window.requestAnimationFrame(creep);
    })();
  });
  document.addEventListener("htmx:xhr:progress", function (event) {
    var btn = progressButton(event);
    if (!btn || !event.detail.lengthComputable || !event.detail.total) return;
    btn._real = true;
    setProgress(btn, (event.detail.loaded / event.detail.total) * 0.95);
  });
  document.addEventListener("htmx:afterRequest", function (event) {
    var btn = progressButton(event);
    if (!btn) return;
    setProgress(btn, 1);
    btn.closest("form").removeAttribute("aria-busy");
    window.setTimeout(function () {
      btn.classList.remove("is-progress");
      btn._p = 0;
      btn.style.setProperty("--progress", "0");
    }, reduce ? 0 : 520);
  });

  function setPreview(url) {
    var preview = document.getElementById("image_url_preview");
    if (!preview) return;
    preview.hidden = !url;
    if (url) preview.setAttribute("src", url);
  }

  document.addEventListener("click", function (event) {
    // Interruptor: cambia de lado al instante (el pulgar viaja con rebote) mientras el servidor responde.
    var sw = event.target.closest("[data-switch]");
    if (sw && !sw.disabled) sw.setAttribute("aria-checked", sw.getAttribute("aria-checked") === "true" ? "false" : "true");
    var hold = event.target.closest("[data-hold-confirm]");
    if (hold) { event.preventDefault(); return; }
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
