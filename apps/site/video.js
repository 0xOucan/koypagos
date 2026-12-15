// Loads the YouTube player only after the visitor asks for it: no third-party request before that.
for (const a of document.querySelectorAll("a[data-youtube]")) {
  a.addEventListener("click", (e) => {
    e.preventDefault();
    const f = document.createElement("iframe");
    f.src = `https://www.youtube-nocookie.com/embed/${a.dataset.youtube}?autoplay=1&rel=0`;
    f.title = a.dataset.title;
    f.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
    f.allowFullscreen = true;
    f.referrerPolicy = "strict-origin-when-cross-origin";
    f.className = "video";
    a.replaceWith(f);
    f.focus();
  });
}
