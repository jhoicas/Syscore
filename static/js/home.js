/* Portada scroll-craft: monta el motor y mueve el divisor-calibrador y el boton flotante.
   Sale del prototipo aprobado. Sin codigo en linea: la CSP solo permite scripts de 'self'.
   Animar solo desde --sc-p (lo escribe el motor en cada acto). */
(function () {
  'use strict';
  if (!window.ScrollCraft) return;
  ScrollCraft.mount(document.body);

  var root = document.documentElement, body = document.body;
  var hero = document.getElementById('hero');
  var peak = document.getElementById('peak');
  var divider = document.querySelector('.divider');
  var reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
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
