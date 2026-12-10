const tabs = document.querySelectorAll("section.tab");
const buttons = document.querySelectorAll("nav button");
const show = (id) => {
  tabs.forEach((tab) => {
    tab.hidden = tab.id !== id;
  });
  buttons.forEach((button) => {
    button.setAttribute("aria-pressed", String(button.dataset.tab === id));
  });
};
const follow = () => {
  const target = document.getElementById(decodeURIComponent(location.hash.slice(1)));
  const tab = target ? target.closest("section.tab") : null;
  if (tab) {
    show(tab.id);
    target.scrollIntoView();
  }
};
buttons.forEach((button) => {
  button.addEventListener("click", () => show(button.dataset.tab));
});
window.addEventListener("hashchange", follow);
show("dependencies");
follow();
