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

  /* ---------- spotlight del ingreso: el mismo lenguaje que el hero de la portada ----------
     <canvas> que sigue al cursor solo con puntero fino y sin reduced-motion; ilumina en verde lima, con
     opacidad baja, los filetes reales del acceso (columna, regla del formulario y campos).
     Canvas 2D identico en Chrome, Safari, Firefox y Edge; cada cuadro solo lee posiciones y pinta. */
  function spotlight(host, opts) {
    if (reduce || !matchMedia('(hover: hover) and (pointer: fine)').matches) return;
    var canvas = document.createElement('canvas');
    var ctx = canvas.getContext && canvas.getContext('2d');
    if (!ctx) return; // sin canvas: queda la estructura estatica
    canvas.className = 'spot';
    canvas.setAttribute('aria-hidden', 'true');
    host.appendChild(canvas);

    var A = '139, 197, 34'; // #8BC522
    var R = opts.radius || 340;
    var dpr = 1, cw = 0, ch = 0;
    var px = null, py = null;           // puntero en coordenadas de ventana (null = fuera)
    var x = 0, y = 0, a = 0, running = false, fresh = true;

    function size(r) {
      dpr = Math.min(2, window.devicePixelRatio || 1);
      var w = Math.round(r.width), h = Math.round(r.height);
      if (w === cw && h === ch && canvas.width === Math.round(w * dpr)) return;
      cw = w; ch = h;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    function edges(el, sides, r0, out) {
      var r = el.getBoundingClientRect();
      if (!r.width || !r.height) return;
      var l = r.left - r0.left, t = r.top - r0.top, rr = l + r.width, b = t + r.height;
      if (sides.indexOf('t') > -1) out.push([l, t, rr, t]);
      if (sides.indexOf('b') > -1) out.push([l, b, rr, b]);
      if (sides.indexOf('l') > -1) out.push([l, t, l, b]);
      if (sides.indexOf('r') > -1) out.push([rr, t, rr, b]);
    }
    function frame() {
      var r = host.getBoundingClientRect();
      var inside = px !== null && px >= r.left && px <= r.right && py >= r.top && py <= r.bottom && r.bottom > 0 && r.top < innerHeight;
      var tx = px - r.left, ty = py - r.top;
      if (inside && fresh) { x = tx; y = ty; fresh = false; }
      if (inside) { x += (tx - x) * 0.2; y += (ty - y) * 0.2; }
      a += ((inside ? 1 : 0) - a) * (inside ? 0.12 : 0.07); // aparece rapido, se desvanece con suavidad
      size(r);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, cw, ch);
      if (a < 0.004 && !inside) { running = false; fresh = true; return; }

      // 1. resplandor sobre la superficie: muy bajo para no restar contraste al texto
      var glow = ctx.createRadialGradient(x, y, 0, x, y, R);
      glow.addColorStop(0, 'rgba(' + A + ',' + (0.075 * a).toFixed(4) + ')');
      glow.addColorStop(0.5, 'rgba(' + A + ',' + (0.028 * a).toFixed(4) + ')');
      glow.addColorStop(1, 'rgba(' + A + ',0)');
      ctx.fillStyle = glow;
      ctx.fillRect(0, 0, cw, ch);

      // 2. lineas de la estructura, encendidas solo cerca del cursor
      var lines = [];
      opts.lines.forEach(function (spec) {
        host.querySelectorAll(spec[0]).forEach(function (el) { edges(el, spec[1], r, lines); });
      });
      var rule = opts.rule ? opts.rule(r) : null;
      if (rule) lines.push(rule);
      var ink = ctx.createRadialGradient(x, y, 0, x, y, R * 0.85);
      ink.addColorStop(0, 'rgba(' + A + ',' + (0.6 * a).toFixed(4) + ')');
      ink.addColorStop(0.55, 'rgba(' + A + ',' + (0.18 * a).toFixed(4) + ')');
      ink.addColorStop(1, 'rgba(' + A + ',0)');
      ctx.strokeStyle = ink;
      ctx.lineWidth = 1;
      ctx.beginPath();
      lines.forEach(function (L) {
        // +0.5: la linea de 1px cae sobre el pixel, igual que los bordes CSS
        var h = L[1] === L[3];
        ctx.moveTo(h ? L[0] : Math.round(L[0]) + 0.5, h ? Math.round(L[1]) + 0.5 : L[1]);
        ctx.lineTo(h ? L[2] : Math.round(L[2]) + 0.5, h ? Math.round(L[3]) + 0.5 : L[3]);
      });
      // 3. marcas de calibracion de la regla central (las mismas del divisor, cada 14px)
      if (rule) {
        if (rule[0] === rule[2]) {
          var rx = Math.round(rule[0]);
          for (var ty0 = Math.floor((y - R) / 14) * 14; ty0 < y + R; ty0 += 14) {
            ctx.moveTo(rx - 11, ty0 + 0.5); ctx.lineTo(rx - 1, ty0 + 0.5);
          }
        } else {
          var ry = Math.round(rule[1]);
          for (var tx0 = Math.floor((x - R) / 14) * 14; tx0 < x + R; tx0 += 14) {
            ctx.moveTo(tx0 + 0.5, ry - 11); ctx.lineTo(tx0 + 0.5, ry - 1);
          }
        }
      }
      ctx.stroke();
      requestAnimationFrame(frame);
    }
    function wake() { if (!running) { running = true; requestAnimationFrame(frame); } }
    addEventListener('pointermove', function (e) {
      if (e.pointerType !== 'mouse' && e.pointerType !== 'pen') return;
      px = e.clientX; py = e.clientY; wake();
    }, { passive: true });
    // Al salir de la ventana, el efecto se desvanece (al salir del bloque, lo decide frame()).
    document.addEventListener('pointerout', function (e) { if (!e.relatedTarget) { px = py = null; wake(); } });
    document.documentElement.addEventListener('pointerleave', function () { px = py = null; wake(); });
    addEventListener('scroll', function () { if (px !== null) wake(); }, { passive: true });
    addEventListener('blur', function () { px = py = null; wake(); });
  }

  var loginStage = document.querySelector("[data-spotlight]");
  if (loginStage) {
    spotlight(loginStage, {
      radius: 320,
      lines: [[".adm-login__col", "lr"], [".adm-input", "tblr"]],
      // Regla horizontal: el filete del formulario extendido a todo lo ancho, con sus marcas de calibracion.
      rule: function (r) {
        var form = loginStage.querySelector(".adm-login__form");
        if (!form) return null;
        var y = form.getBoundingClientRect().top - r.top;
        return [0, y, r.width, y];
      }
    });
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
