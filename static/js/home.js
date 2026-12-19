/* Paginas publicas. En todas: micro-interacciones (boton iman, carga progresiva de fotos y envio
   del formulario con barra de progreso). En portada, ademas: menu movil, carrusel tecnico (botones,
   indicador con inercia, teclado y arrastre), motor scroll-craft, divisor-calibrador y boton flotante.
   Sin codigo en linea: la CSP solo permite scripts de 'self'. El scroll se anima solo desde --sc-p.
   Con prefers-reduced-motion no hay movimiento: solo cambios de estado. */
(function () {
  'use strict';
  var reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;

  /* ---------- carga progresiva: barrido hasta que la foto llega; si ya estaba en cache, sin transicion ---------- */
  function initImages() {
    document.querySelectorAll('.ph--img img, .page__img img').forEach(function (img) {
      var box = img.parentElement;
      if (img.complete && img.naturalWidth > 0) { box.classList.add('is-loaded', 'is-instant'); return; }
      box.classList.add('is-loading');
      img.addEventListener('load', function () {
        box.classList.add('is-loaded');
        box.classList.remove('is-loading');
      }, { once: true });
      img.addEventListener('error', function () {
        box.classList.add('is-loaded', 'is-error');
        box.classList.remove('is-loading');
      }, { once: true });
    });
  }

  /* ---------- boton iman: solo escritorio con raton fino; el rotulo se desplaza un poco mas (CSS) ---------- */
  function initMagnets() {
    if (reduce || !matchMedia('(hover: hover) and (pointer: fine) and (min-width: 1024px)').matches) return;
    var mags = Array.prototype.slice.call(document.querySelectorAll('[data-magnet]'));
    if (!mags.length) return;
    var RANGE = 32, PULL = 0.3, MAX = 9, px = -1e4, py = -1e4, queued = false;
    function lim(v) { return Math.max(-MAX, Math.min(MAX, v)); }
    function set(el, x, y) {
      el.style.setProperty('--mx', x.toFixed(2) + 'px');
      el.style.setProperty('--my', y.toFixed(2) + 'px');
    }
    function apply() {
      queued = false;
      mags.forEach(function (el) {
        var r = el.getBoundingClientRect();
        if (!r.width) return;
        var dx = px - (r.left + r.width / 2), dy = py - (r.top + r.height / 2);
        if (Math.abs(dx) < r.width / 2 + RANGE && Math.abs(dy) < r.height / 2 + RANGE) {
          el.classList.add('is-magnet');
          set(el, lim(dx * PULL), lim(dy * PULL));
        } else if (el.classList.contains('is-magnet')) {
          el.classList.remove('is-magnet'); // vuelve con un rebote corto (transicion en site.css)
          set(el, 0, 0);
        }
      });
    }
    function queue() { if (!queued) { queued = true; requestAnimationFrame(apply); } }
    addEventListener('pointermove', function (e) {
      if (e.pointerType !== 'mouse') return;
      px = e.clientX; py = e.clientY; queue();
    }, { passive: true });
    addEventListener('scroll', queue, { passive: true });
    document.documentElement.addEventListener('pointerleave', function () { px = py = -1e4; queue(); });
  }

  /* ---------- envio con progreso: el boton se recoge en una barra y se llena hasta la respuesta ---------- */
  function progressButton(e) {
    var elt = e.detail && e.detail.elt;
    return elt && elt.querySelector ? elt.querySelector('[data-progress]') : null;
  }
  function setProgress(btn, p) { btn._p = p; btn.style.setProperty('--progress', p.toFixed(3)); }
  function initProgress() {
    document.addEventListener('htmx:beforeRequest', function (e) {
      var btn = progressButton(e);
      if (!btn) return;
      btn.classList.remove('is-done');
      btn.classList.add('is-progress');
      btn.closest('form').setAttribute('aria-busy', 'true');
      setProgress(btn, 0.06);
      if (reduce) { setProgress(btn, 0.5); return; }
      // Sin datos de avance real, se acerca a 90% cada vez mas despacio.
      (function creep() {
        if (!btn.classList.contains('is-progress') || btn.classList.contains('is-done')) return;
        setProgress(btn, btn._p + (0.9 - btn._p) * 0.006);
        requestAnimationFrame(creep);
      })();
    });
    document.addEventListener('htmx:afterRequest', function (e) {
      var btn = progressButton(e);
      if (!btn || !btn.isConnected) return;
      btn.classList.add('is-done');
      setProgress(btn, 1);
      btn.closest('form').removeAttribute('aria-busy');
      setTimeout(function () { btn.classList.remove('is-progress', 'is-done'); setProgress(btn, 0); }, reduce ? 0 : 520);
    });
  }

  /* ---------- menu movil: crece desde el boton (transform-origin = centro del boton) ---------- */
  function initMenu() {
    var btn = document.querySelector('[data-menu-toggle]');
    var menu = document.getElementById(btn ? btn.getAttribute('aria-controls') : '');
    if (!btn || !menu) return;
    var timer = 0;
    function isOpen() { return btn.getAttribute('aria-expanded') === 'true'; }
    function open() {
      clearTimeout(timer);
      menu.hidden = false;
      var b = btn.getBoundingClientRect(), m = menu.getBoundingClientRect();
      menu.style.setProperty('--ox', (b.left + b.width / 2 - m.left).toFixed(1) + 'px');
      menu.style.setProperty('--oy', (b.top + b.height / 2 - m.top).toFixed(1) + 'px');
      void menu.offsetWidth; // fija el estado inicial antes de crecer
      menu.classList.add('is-open');
      btn.setAttribute('aria-expanded', 'true');
      btn.setAttribute('aria-label', 'Cerrar menú');
      var first = menu.querySelector('a');
      if (first) first.focus({ preventScroll: true });
    }
    function close(returnFocus) {
      if (!isOpen()) return;
      menu.classList.remove('is-open');
      btn.setAttribute('aria-expanded', 'false');
      btn.setAttribute('aria-label', 'Abrir menú');
      timer = setTimeout(function () { if (!isOpen()) menu.hidden = true; }, reduce ? 0 : 380);
      if (returnFocus) btn.focus();
    }
    btn.addEventListener('click', function () { if (isOpen()) close(false); else open(); });
    menu.addEventListener('click', function (e) { if (e.target.closest('a')) close(false); });
    document.addEventListener('click', function (e) {
      if (isOpen() && !menu.contains(e.target) && !btn.contains(e.target)) close(false);
    });
    document.addEventListener('keydown', function (e) { if (e.key === 'Escape' && isOpen()) close(true); });
    addEventListener('resize', function () { if (isOpen() && !btn.offsetParent) close(false); });
  }

  initImages();
  initMagnets();
  initProgress();
  initMenu();

  /* ---------- carrusel: el desplazamiento y el snap son nativos (CSS); esto solo los controla ---------- */
  function initCarousel(root) {
    var track = root.querySelector('[data-carousel-track]');
    if (!track) return;
    var slides = Array.prototype.slice.call(track.children);
    var prev = root.querySelector('[data-carousel-prev]');
    var next = root.querySelector('[data-carousel-next]');
    var dots = Array.prototype.slice.call(root.querySelectorAll('[data-carousel-dot]'));
    var ticking = false;
    var dotsBox = root.querySelector('.rail__dots');
    var ink = root.querySelector('.rail__ink');
    var inkAt = -1, inkLock = -1, lockTimer = 0;

    // Indicador con inercia: hacia adelante, el borde derecho sale primero y el izquierdo lo alcanza (y al reves).
    function placeInk(i, instant) {
      if (!ink || !dotsBox || !dots[i]) return;
      var box = dotsBox.getBoundingClientRect(), bar = dots[i].firstElementChild.getBoundingClientRect();
      if (instant || inkAt < 0) ink.classList.remove('is-fwd', 'is-back');
      else if (i !== inkAt) { ink.classList.toggle('is-fwd', i > inkAt); ink.classList.toggle('is-back', i < inkAt); }
      ink.style.setProperty('--l', (bar.left - box.left).toFixed(1) + 'px');
      ink.style.setProperty('--r', (box.right - bar.right).toFixed(1) + 'px');
      ink.style.setProperty('--t', (bar.top - box.top + bar.height / 2).toFixed(1) + 'px');
      if (inkAt < 0) { ink.classList.add('is-ready'); dotsBox.classList.add('has-ink'); }
      inkAt = i;
    }

    function padLeft() { return parseFloat(getComputedStyle(track).paddingLeft) || 0; }
    function targetLeft(i) { return Math.max(0, slides[i].offsetLeft - padLeft()); }
    function maxLeft() { return track.scrollWidth - track.clientWidth; }
    function current() {
      // La diapositiva cuyo borde izquierdo queda mas cerca del inicio visible; al final del recorrido, la ultima.
      if (track.scrollLeft >= maxLeft() - 2) return slides.length - 1;
      var best = 0, bestDist = Infinity;
      for (var i = 0; i < slides.length; i++) {
        var d = Math.abs(targetLeft(i) - track.scrollLeft);
        if (d < bestDist) { best = i; bestDist = d; }
      }
      return best;
    }
    function go(i) {
      i = Math.min(slides.length - 1, Math.max(0, i));
      // El indicador va directo al destino; mientras el carril se desliza no pasa por las intermedias.
      placeInk(i);
      inkLock = i;
      clearTimeout(lockTimer);
      lockTimer = setTimeout(function () { inkLock = -1; onScroll(); }, reduce ? 50 : 700);
      track.scrollTo({ left: Math.min(targetLeft(i), maxLeft()), behavior: reduce ? 'auto' : 'smooth' });
    }
    function update() {
      ticking = false;
      var i = current();
      dots.forEach(function (d, n) {
        if (n === i) d.setAttribute('aria-current', 'true'); else d.removeAttribute('aria-current');
      });
      if (inkLock < 0) placeInk(i);
      if (prev) prev.disabled = track.scrollLeft <= 2;
      if (next) next.disabled = track.scrollLeft >= maxLeft() - 2;
    }
    function onScroll() { if (!ticking) { ticking = true; requestAnimationFrame(update); } }

    track.addEventListener('scroll', onScroll, { passive: true });
    addEventListener('resize', function () { placeInk(current(), true); onScroll(); });
    track.addEventListener('scrollend', function () { if (inkLock >= 0) { clearTimeout(lockTimer); inkLock = -1; onScroll(); } });
    if (prev) prev.addEventListener('click', function () { go(current() - 1); });
    if (next) next.addEventListener('click', function () { go(current() + 1); });
    dots.forEach(function (d, n) { d.addEventListener('click', function () { go(n); }); });

    // Teclado: con el foco en el carrusel (o en sus controles) las flechas cambian de diapositiva.
    root.addEventListener('keydown', function (e) {
      if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
      var t = e.target;
      if (t && t.closest && t.closest('input, textarea, select')) return;
      e.preventDefault();
      go(current() + (e.key === 'ArrowRight' ? 1 : -1));
    });

    // Arrastre suave con raton (el tactil ya desliza de forma nativa). Al soltar, se asienta en la mas cercana.
    var down = false, startX = 0, startLeft = 0, moved = false;
    track.addEventListener('pointerdown', function (e) {
      if (e.pointerType !== 'mouse' || e.button !== 0) return;
      down = true; moved = false; startX = e.clientX; startLeft = track.scrollLeft;
    });
    addEventListener('pointermove', function (e) {
      if (!down) return;
      var dx = e.clientX - startX;
      if (!moved && Math.abs(dx) > 4) { moved = true; track.classList.add('is-dragging'); }
      if (moved) track.scrollLeft = startLeft - dx;
    });
    function release() {
      if (!down) return;
      down = false;
      if (!moved) return;
      var i = current();
      track.classList.remove('is-dragging');
      go(i);
    }
    addEventListener('pointerup', release);
    addEventListener('pointercancel', release);
    // Un arrastre no debe abrir el enlace sobre el que termina.
    track.addEventListener('click', function (e) { if (moved) { e.preventDefault(); moved = false; } }, true);

    update();
  }
  document.querySelectorAll('[data-carousel]').forEach(initCarousel);

  if (!window.ScrollCraft) return;

  // Movil: recorridos mas cortos para que el desplazamiento no pese (el motor lee data-sc-span al montar).
  if (matchMedia('(max-width: 767px)').matches) {
    [['hero', 1.25], ['cobertura', 1.8], ['peak', 4.4]].forEach(function (a) {
      var el = document.getElementById(a[0]);
      if (el && el.hasAttribute('data-sc-span')) el.setAttribute('data-sc-span', a[1]);
    });
  }
  ScrollCraft.mount(document.body);

  var root = document.documentElement, body = document.body;
  var hero = document.getElementById('hero');
  var peak = document.getElementById('peak');
  var divider = document.querySelector('.divider');
  function clamp(v, a, b) { return Math.min(b, Math.max(a, v)); }
  function ease(t) { return t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2; }
  function pOf(el) { return parseFloat(getComputedStyle(el).getPropertyValue('--sc-p')) || 0; }
  var last = '';

  function frame() {
    var vh = innerHeight;
    var s = 50;
    var pr = peak ? peak.getBoundingClientRect() : null;
    if (pr) {
      if (reduce) { s = pr.top < vh * 0.5 ? 0 : 50; }
      else { s = 50 * (1 - ease(clamp((pOf(peak) - 0.12) / 0.5, 0, 1))); }
    }
    var max = document.documentElement.scrollHeight - vh;
    var prog = max > 0 ? clamp(scrollY / max, 0, 1) : 0;
    prog = Math.round(prog * 50) / 50;
    var sv = Math.round(s * 2) / 2;
    root.style.setProperty('--split-n', sv);
    root.style.setProperty('--prog', prog);
    var sig = 's' + sv + 'p' + prog;
    if (divider && sig !== last) { divider.setAttribute('data-sc-verify-state', sig); last = sig; }

    var hr = hero ? hero.getBoundingClientRect() : null;
    var heroOpen = hr ? hr.bottom > vh * 0.2 : false;
    // Pico a la vista: desde que entra hasta que sale; despues (contacto y pie) ya no hay mitades.
    var peakNear = pr ? (pr.top < vh * 0.6 && pr.bottom > vh * 0.5) : false;
    // El divisor solo vive mientras hay mitades que separar: portada y pico.
    body.setAttribute('data-divider', (heroOpen || peakNear) ? 'on' : 'off');
    // El boton flotante se retira donde ya hay un CTA grande (portada y cierre del pico).
    var fabOff = (hr && hr.bottom > vh * 0.35) || (pr && pr.top < 0 && pr.bottom > vh * 0.5 && pOf(peak) > 0.76);
    body.setAttribute('data-fab', fabOff ? 'off' : 'on');
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
})();
