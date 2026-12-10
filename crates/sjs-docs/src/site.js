const finder = document.getElementById("finder");
const box = document.getElementById("search");
const modules = document.querySelectorAll("section.module");
finder.hidden = false;
box.addEventListener("input", () => {
  const query = box.value.trim().toLowerCase();
  modules.forEach((module) => {
    let shown = 0;
    module.querySelectorAll("li[data-search]").forEach((item) => {
      const found = item.dataset.search.includes(query);
      item.hidden = !found;
      shown += found ? 1 : 0;
    });
    module.hidden = query !== "" ? shown === 0 : false;
  });
});
