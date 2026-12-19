// Muestra el logo real solo si el archivo existe; si no, queda el wordmark tipografico.
(function () {
  function show(img) { img.hidden = false; img.closest(".logo").classList.add("has-img"); }
  document.querySelectorAll("[data-logo-img]").forEach(function (img) {
    if (img.complete) { if (img.naturalWidth > 0) show(img); return; }
    img.addEventListener("load", function () { if (img.naturalWidth > 0) show(img); });
  });
})();
