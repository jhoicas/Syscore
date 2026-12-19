/* Portada scroll-craft: monta el motor, mueve el divisor-calibrador y el boton flotante,
   y controla el carrusel tecnico (botones, indicadores, teclado y arrastre con raton).
   Sale del prototipo aprobado. Sin codigo en linea: la CSP solo permite scripts de 'self'.
   Animar solo desde --sc-p (lo escribe el motor en cada acto). */
(function () {
  'use strict';
  var reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;

  /* ---------- carrusel: el desplazamiento y el snap son nativos (CSS); esto solo los controla ---------- */
  function initCarousel(root) {
    var track = root.querySelector('[data-carousel-track]');
    if (!track) return;
    var slides = Array.prototype.slice.call(track.children);
    var prev = root.querySelector('[data-carousel-prev]');
    var next = root.querySelector('[data-carousel-next]');
    var dots = Array.prototype.slice.call(root.querySelectorAll('[data-carousel-dot]'));
    var ticking = false;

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
      track.scrollTo({ left: Math.min(targetLeft(i), maxLeft()), behavior: reduce ? 'auto' : 'smooth' });
    }
    function update() {
      ticking = false;
      var i = current();
      dots.forEach(function (d, n) {
        if (n === i) d.setAttribute('aria-current', 'true'); else d.removeAttribute('aria-current');
      });
      if (prev) prev.disabled = track.scrollLeft <= 2;
      if (next) next.disabled = track.scrollLeft >= maxLeft() - 2;
    }
    function onScroll() { if (!ticking) { ticking = true; requestAnimationFrame(update); } }

    track.addEventListener('scroll', onScroll, { passive: true });
    addEventListener('resize', onScroll);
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
