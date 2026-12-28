// On phones the bar holds four screens; "More" opens the rest.

const more = document.getElementById("nav-more");

function setOpen(open) {
  document.body.classList.toggle("nav-open", open);
  more.setAttribute("aria-expanded", String(open));
}

more.addEventListener("click", (event) => {
  event.stopPropagation();
  setOpen(!document.body.classList.contains("nav-open"));
});

// Choosing a screen, or tapping anywhere else, closes the sheet.
document.addEventListener("click", () => setOpen(false));
