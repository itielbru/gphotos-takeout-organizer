(function () {
  try {
    var stored = localStorage.getItem("color-scheme");
    var meta = document.querySelector('meta[name="color-scheme"]');
    if (stored === "light" || stored === "dark") {
      if (meta) meta.setAttribute("content", stored);
      document.documentElement.dataset.theme = stored;
    } else {
      if (meta) meta.setAttribute("content", "light dark");
      document.documentElement.dataset.theme = "system";
    }
  } catch (_) {
    document.documentElement.dataset.theme = "system";
  }
})();
