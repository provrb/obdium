// Folding of the header and of screen descriptions.

const header = document.querySelector(".header");
const toggle = document.getElementById("header-toggle");

function setOpen(open) {
  header.classList.toggle("open", open);
  toggle.setAttribute("aria-expanded", String(open));
  localStorage.setItem("headerOpen", open);
}

setOpen(localStorage.getItem("headerOpen") === "true");

const flip = () => setOpen(!header.classList.contains("open"));
toggle.addEventListener("click", flip);
header.querySelector(".info").addEventListener("click", flip);

for (const title of document.querySelectorAll(".screen > .screen-label")) {
  title.addEventListener("click", () => title.parentElement.classList.toggle("show-details"));
}
