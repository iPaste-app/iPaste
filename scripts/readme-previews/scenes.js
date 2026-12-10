// Populate the website's prerendered components before the offline image export.
function populateHistory(panel, { locale, messages, copy }) {
  const colors = {
    bookmarks: "#0284C7", snippets: "#4F46E5", assets: "#0D9488", docs: "#D97706", notes: "#9333EA",
  };
  const names = copy.categories;
  const entries = [
    { type: "link", group: "bookmarks", value: "https://ipaste.app", minutes: 82, pinned: true },
    { type: "image", group: "assets", metric: "240 × 160", minutes: 1 },
    { type: "color", group: "assets", value: "#0F766E", minutes: 3 },
    { type: "file", group: "docs", value: copy.brief, metric: "701 B", minutes: 6 },
    { type: "text", group: "notes", value: copy.review, minutes: 8 },
    { type: "html", group: "snippets", value: '<link rel="icon"\n  href="/icon.svg">', minutes: 27 },
  ];

  const rail = panel.querySelector(".aw__rail");
  const history = rail.querySelector(".is-active");
  const newCategory = rail.querySelector(".aw__newcat");
  const categoryTemplate = rail.querySelector(".aw__cat:not(.is-active)");
  history.querySelector("b").textContent = entries.length;
  const categories = Object.entries(colors).map(([group, color]) => {
    const category = categoryTemplate.cloneNode(true);
    category.style.setProperty("--category", color);
    category.querySelector("span").textContent = names[group];
    category.querySelector("b").textContent = entries.filter(entry => entry.group === group).length;
    return category;
  });
  const scroller = document.createElement("div");
  scroller.className = "aw__categories";
  scroller.append(history, ...categories);
  rail.replaceChildren(scroller, newCategory);

  const grid = panel.querySelector(".aw__grid");
  const templates = Object.fromEntries([...grid.children].map(card => [card.dataset.clip, card]));
  const tagTemplate = grid.querySelector(".aw__tag");
  const relative = new Intl.RelativeTimeFormat(locale, { style: "short" });
  const characters = new Intl.Segmenter(locale, { granularity: "grapheme" });
  const labels = {
    link: messages["content.link"], image: messages["content.image"], file: messages["demo.file"],
    text: messages["content.textSingular"], color: messages["content.color"], html: "HTML",
  };
  const cards = entries.map(({ type, group, value, minutes, pinned, metric }, index) => {
    const card = (templates[type] ?? templates.text).cloneNode(true);
    card.dataset.clip = type;
    card.style.setProperty("--category", colors[group]);
    card.classList.toggle("is-selected", index === 0);
    card.querySelector("strong").textContent = labels[type];
    card.querySelector(".aw__pin").hidden = !pinned;
    card.querySelector("time").textContent = minutes < 60
      ? relative.format(-minutes, "minute") : relative.format(-Math.round(minutes / 60), "hour");
    const body = card.querySelector("[data-value]");
    if (value !== undefined) body.textContent = value;
    if (type === "color") {
      card.querySelector("header use").setAttribute("href", "#i-palette");
      body.className = "aw__color";
      body.style.setProperty("--swatch", value);
    }
    if (type === "html") card.querySelector("header use").setAttribute("href", "#i-code");
    const size = document.createElement("span");
    size.textContent = metric ?? messages["stats.chars"].replace("{value}", [...characters.segment(value)].length);
    const tag = tagTemplate.cloneNode(true);
    tag.querySelector("span").textContent = names[group];
    card.querySelector("footer").replaceChildren(size, tag);
    return card;
  });
  grid.replaceChildren(...cards);
}

function populateAccounts(frame, messages) {
  frame.querySelector('[data-view="home"]').hidden = true;
  frame.querySelector('[data-view="list"]').hidden = false;
  const list = frame.querySelector(".auth-accounts");
  const [, cloudflare, gitlab] = list.children;
  cloudflare.querySelector("[data-name]").textContent = "atlas-infra";
  gitlab.querySelector("[data-name]").textContent = "atlas/web";
  gitlab.hidden = false;
  const accounts = [
    ["Figma", "atlas-design", "614852"], ["Linear", "atlas-studio", "091764"],
    ["Vercel", "web-platform", "583701"],
  ];
  for (const [issuer, name, digits] of accounts) {
    const card = gitlab.cloneNode(true);
    card.dataset.account = list.children.length;
    card.querySelector("[data-issuer]").textContent = issuer;
    card.querySelector("[data-name]").textContent = name;
    card.querySelector("[data-digits]").textContent = digits;
    list.append(card);
  }
  for (const card of list.children) {
    card.querySelector("[data-seconds]").textContent = "24s";
    card.querySelector("[data-arc]").setAttribute("stroke-dashoffset", "20");
  }
  frame.querySelector("[data-count]").textContent = messages["auth.count"].replace("{count}", list.children.length);
}

function showImageContextMenu(panel, shareFrame) {
  const grid = panel.querySelector(".aw__grid");
  grid.insertBefore(grid.querySelector('[data-clip="file"]'), grid.querySelector('[data-clip="color"]'));
  grid.querySelector(".is-selected").classList.remove("is-selected");
  const imageCard = grid.querySelector('[data-clip="image"]');
  imageCard.classList.add("is-selected");
  const menu = shareFrame.querySelector(".demo-menu:not(.demo-submenu)").cloneNode(true);
  menu.hidden = false;
  menu.classList.add("readme-image-menu");
  imageCard.append(menu);
}

function renderReadmePreviews(options) {
  const panel = document.querySelector("#clipboard .aw__topbar").parentElement;
  panel.setAttribute("data-panel", "");
  panel.querySelector(".aw__search span").textContent = options.messages["demo.search"];
  populateHistory(panel, options);
  const shareFrame = document.querySelector("#lan-share");
  shareFrame.querySelector("[data-panel]").replaceWith(panel.cloneNode(true));
  if (options.clipboardMenu) showImageContextMenu(panel, shareFrame);
  populateAccounts(document.querySelector("#authenticator"), options.messages);
}

// Validate the window and its contents at their actual capture size.
function checkPreviewGeometry(frame) {
  const canvas = frame.getBoundingClientRect();
  const stage = frame.querySelector(".demo-stage").getBoundingClientRect();
  const cards = [...frame.querySelectorAll(".aw__grid > article, .auth-accounts > article")]
    .map(card => card.getBoundingClientRect());
  const columns = new Set(cards.map(card => Math.round(card.left)));
  const rows = new Map();
  for (const card of cards) {
    const top = Math.round(card.top);
    rows.set(top, (rows.get(top) ?? 0) + 1);
  }
  const invalidCard = cards.some(card => card.width <= card.height || card.height <= 0
    || card.left < stage.left || card.top < stage.top || card.right > stage.right || card.bottom > stage.bottom);
  if (canvas.height <= canvas.width || stage.height <= stage.width || invalidCard
      || cards.length !== 6 || columns.size !== 2 || rows.size !== 3 || [...rows.values()].some(count => count !== 2)) {
    throw new Error(`${document.documentElement.lang}/${frame.id}: canvas ${canvas.width}×${canvas.height}, `
      + `window ${stage.width}×${stage.height}, ${cards.length} cards in ${columns.size} columns and ${rows.size} rows`);
  }
  const rail = frame.querySelector(".aw__rail");
  if (rail && rail.getBoundingClientRect().bottom > cards[0].top) {
    throw new Error(`${frame.id}: the category bar overlaps the first row`);
  }
  const menu = frame.querySelector(".readme-image-menu")?.getBoundingClientRect();
  if (menu && (menu.left < stage.left + stage.width / 2 || menu.right >= stage.right
      || menu.top <= stage.top || menu.bottom >= stage.bottom)) {
    throw new Error(`${frame.id}: image context menu must fit in the right half of the window. `
      + JSON.stringify({ menu, stage }));
  }
  const labels = frame.querySelectorAll(".aw__cat > span, .aw__card header strong, .aw__card time, .aw__tag > span");
  const clipped = [...labels].filter(label => label.scrollWidth > label.clientWidth + 1);
  if (clipped.length) {
    throw new Error(`${document.documentElement.lang}/${frame.id}: clipped text in ${clipped.map(s => s.textContent).join(", ")}`);
  }
  const description = frame.querySelector('[data-clip="text"] .aw__excerpt');
  if (description && description.scrollHeight > description.clientHeight + 1) {
    throw new Error(`${document.documentElement.lang}/${frame.id}: clipboard description is cut off`);
  }
}
