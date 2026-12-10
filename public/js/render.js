import {
  state,
  activeMachine,
  allMaterials,
  collectionName,
  keyOf,
} from "./state.js";
import { t, getLanguage } from "./i18n.js";
import {
  escapeHtml,
  extensionLabel,
  formatDate,
  formatMm,
  formatSize,
} from "./util.js";
import {
  cachedPreview,
  loadPreview,
  renderPreviewInto,
} from "./preview.js";

const collator = new Intl.Collator("de", { numeric: true, sensitivity: "base" });

export function isFavorite(item) {
  const key = keyOf(item.path);
  return (state.config?.favorites || []).some((entry) => keyOf(entry) === key);
}

export function visibleItems() {
  const filter = state.filter;
  const query = filter.query.trim().toLowerCase();
  let items = state.items.slice();

  items = items.filter((item) => {
    if (filter.kind !== "all" && item.kind !== filter.kind) return false;
    if (filter.material !== "all" && (item.material || "") !== filter.material) {
      return false;
    }
    if (filter.favorites && !isFavorite(item)) return false;
    if (
      filter.collection !== "all" &&
      !(item.collections || []).includes(filter.collection)
    ) {
      return false;
    }
    if (query) {
      const haystack = [
        item.name,
        item.material,
        item.note,
        item.ext,
        item.folder,
        ...(item.tags || []),
      ]
        .join(" ")
        .toLowerCase();
      if (!haystack.includes(query)) return false;
    }
    return true;
  });

  if (filter.recent) {
    const order = new Map(
      (state.config?.history || []).map((entry) => [keyOf(entry.path), entry.at]),
    );
    items = items.filter((item) => order.has(keyOf(item.path)));
    items.sort(
      (a, b) =>
        (order.get(keyOf(b.path)) || 0) - (order.get(keyOf(a.path)) || 0),
    );
    return items;
  }

  items.sort((a, b) => {
    switch (state.sort) {
      case "date":
        return (b.modified || 0) - (a.modified || 0);
      case "size":
        return (b.size || 0) - (a.size || 0);
      case "material": {
        const compare = collator.compare(a.material || "", b.material || "");
        return compare !== 0 ? compare : collator.compare(a.name, b.name);
      }
      default:
        return collator.compare(a.name, b.name);
    }
  });
  return items;
}

export function renderAll() {
  renderChips();
  renderMaterials();
  renderGrid();
}

function renderChips() {
  const container = document.getElementById("collectionChips");
  if (!container) return;
  const filter = state.filter;
  const parts = [];

  parts.push(
    `<button class="chip ${
      filter.collection === "all" && !filter.favorites && !filter.recent
        ? "active"
        : ""
    }" data-chip="all">${escapeHtml(t("filter.all"))}</button>`,
  );
  parts.push(
    `<button class="chip ${filter.favorites ? "active" : ""}" data-chip="favorites">★ ${escapeHtml(
      t("filter.favorites"),
    )}</button>`,
  );
  parts.push(
    `<button class="chip ${filter.recent ? "active" : ""}" data-chip="recent">◷ ${escapeHtml(
      t("filter.recent"),
    )}</button>`,
  );
  (state.config?.collections || []).forEach((collection) => {
    const count = state.items.filter((item) =>
      (item.collections || []).includes(collection.id),
    ).length;
    parts.push(
      `<button class="chip ${
        filter.collection === collection.id ? "active" : ""
      }" data-chip="collection" data-id="${escapeHtml(
        collection.id,
      )}"><span class="dot"></span>${escapeHtml(collection.name)}${
        count ? ` · ${count}` : ""
      }</button>`,
    );
  });
  container.innerHTML = parts.join("");
}

function renderMaterials() {
  const select = document.getElementById("materialFilter");
  if (!select) return;
  const materials = allMaterials();
  const current = state.filter.material;
  select.innerHTML = [
    `<option value="all">${escapeHtml(t("filter.allMaterials"))}</option>`,
    ...materials.map(
      (material) =>
        `<option value="${escapeHtml(material)}">${escapeHtml(material)}</option>`,
    ),
  ].join("");
  if (current !== "all" && !materials.includes(current)) {
    state.filter.material = "all";
  }
  select.value = state.filter.material;
}

export function renderGrid() {
  const grid = document.getElementById("grid");
  const empty = document.getElementById("empty");
  if (!grid || !empty) return;

  const items = visibleItems();
  grid.classList.toggle("list", state.config?.view === "list");
  grid.innerHTML = items.map(cardHtml).join("");
  attachObserver();

  const hasFolder = (state.config?.folders || []).length > 0;
  const showEmpty = items.length === 0;
  empty.classList.toggle("hidden", !showEmpty);
  grid.classList.toggle("hidden", showEmpty);
  const addButton = document.getElementById("emptyAdd");
  if (addButton) {
    addButton.classList.toggle("hidden", hasFolder && state.items.length > 0);
  }
  const title = empty.querySelector("h1");
  const text = empty.querySelector("p");
  if (title && text) {
    if (state.items.length > 0) {
      title.textContent = getLanguage() === "en" ? "No matches" : "Keine Treffer";
      text.textContent =
        getLanguage() === "en"
          ? "Change the search or the filters."
          : "Ändere die Suche oder die Filter.";
    } else {
      title.textContent = t("empty.title");
      text.textContent = t("empty.text");
    }
  }

  updateCount(items.length);
}

function updateCount(count) {
  const label = document.getElementById("countLabel");
  if (label) label.textContent = String(count);
  const scanInfo = document.getElementById("scanInfo");
  if (scanInfo) {
    scanInfo.textContent = t("status.items", { n: state.items.length });
  }
}

function cardHtml(item) {
  const machine = activeMachine();
  const path = escapeHtml(item.path);
  const favorite = isFavorite(item);
  const dims =
    item.widthMm && item.heightMm
      ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
      : t("detail.unknown");
  const fit = fitState(item, machine);

  const tags = tagsHtml(item);
  const dots = dotHtml(item);

  const meta = [
    extensionLabel(item.ext),
    dims,
    formatSize(item.size),
  ].join(" · ");

  return `<article class="card" data-path="${path}" tabindex="0">
    <div class="thumb" data-path="${path}">
      <div class="thumb-sheet"><div class="thumb-loading">…</div></div>
      ${fit ? `<span class="thumb-badge ${fit.className}">${escapeHtml(fit.label)}</span>` : `<span class="thumb-badge hidden"></span>`}
      <button class="star-btn ${favorite ? "active" : ""}" data-star="${path}" type="button" title="${escapeHtml(
        t("filter.favorites"),
      )}">★</button>
      <div class="layer-stack">${dots}</div>
      <div class="ruler"><span class="r-min">0</span><span class="r-max">${
        item.widthMm ? `${formatMm(item.widthMm)} mm` : ""
      }</span></div>
    </div>
    <div class="card-body">
      <h3 class="card-name" title="${escapeHtml(item.name)}">${escapeHtml(
        item.name,
      )}</h3>
      <div class="card-meta">${escapeHtml(meta)}</div>
      <div class="card-tags">${tags}</div>
    </div>
    <span class="list-dims">${escapeHtml(dims)}</span>
    <span class="list-size">${escapeHtml(formatSize(item.size))} · ${escapeHtml(
      formatDate(item.modified),
    )}</span>
  </article>`;
}

function tagsHtml(item) {
  const tags = [];
  if (item.material) {
    tags.push(`<span class="tag">${escapeHtml(item.material)}</span>`);
  }
  if (item.thicknessMm) {
    tags.push(
      `<span class="tag accent">${formatMm(item.thicknessMm)} mm</span>`,
    );
  }
  if ((item.layers || []).length > 1) {
    tags.push(
      `<span class="tag">${item.layers.length} ${escapeHtml(t("detail.layer"))}</span>`,
    );
  }
  return tags.join("");
}

function dotHtml(item) {
  return (item.layers || [])
    .slice(0, 6)
    .map(
      (layer) =>
        `<span class="layer-dot" style="background:${escapeHtml(
          layer.color || "#1b1a17",
        )}"></span>`,
    )
    .join("");
}

function fitState(item, machine) {
  if (!machine || !item.widthMm || !item.heightMm) return null;
  const fits =
    item.widthMm <= machine.widthMm + 0.01 &&
    item.heightMm <= machine.heightMm + 0.01;
  return {
    className: fits ? "ok" : "bad",
    label: fits ? t("card.fit") : t("card.tooBig"),
  };
}

let observer = null;

function attachObserver() {
  observer?.disconnect();
  const root = document.getElementById("content");
  observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        observer.unobserve(entry.target);
        paintThumb(entry.target);
      }
    },
    { root, rootMargin: "260px" },
  );
  document.querySelectorAll(".thumb[data-path]").forEach((thumb) => {
    observer.observe(thumb);
  });
}

function paintThumb(thumb) {
  const path = thumb.dataset.path;
  const sheet = thumb.querySelector(".thumb-sheet");
  if (!sheet) return;
  const preview = cachedPreview(path);
  if (preview) {
    renderPreviewInto(sheet, preview, path, { compact: true });
    updateThumbChrome(thumb, preview);
    return;
  }
  loadPreview(path).then((result) => {
    if (!thumb.isConnected) return;
    renderPreviewInto(sheet, result, path, { compact: true });
    updateThumbChrome(thumb, result);
  });
}

function updateThumbChrome(thumb, preview) {
  const path = thumb.dataset.path;
  const item = state.items.find((entry) => entry.path === path);
  if (!item) return;

  const badge = thumb.querySelector(".thumb-badge");
  if (badge) {
    const fit = fitState(item, activeMachine());
    if (fit) {
      badge.textContent = fit.label;
      badge.className = `thumb-badge ${fit.className}`;
    } else {
      badge.className = "thumb-badge hidden";
    }
  }

  const ruler = thumb.querySelector(".r-max");
  if (ruler && item.widthMm) {
    ruler.textContent = `${formatMm(item.widthMm)} mm`;
  }

  const card = thumb.closest(".card");
  const tags = card?.querySelector(".card-tags");
  if (tags) tags.innerHTML = tagsHtml(item);
  const dots = thumb.querySelector(".layer-stack");
  if (dots) dots.innerHTML = dotHtml(item);
  const meta = card?.querySelector(".card-meta");
  if (meta) {
    meta.textContent = [
      extensionLabel(item.ext),
      item.widthMm && item.heightMm
        ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
        : t("detail.unknown"),
      formatSize(item.size),
    ].join(" · ");
  }
  const dims = card?.querySelector(".list-dims");
  if (dims) {
    dims.textContent =
      item.widthMm && item.heightMm
        ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
        : t("detail.unknown");
  }
  if (preview?.kind === "none") {
    const dots = thumb.querySelector(".layer-stack");
    if (dots) dots.innerHTML = "";
  }
}

document.addEventListener("preview-loaded", (event) => {
  const { path } = event.detail;
  const item = state.items.find((entry) => entry.path === path);
  if (!item) return;
  document.querySelectorAll(".thumb[data-path]").forEach((thumb) => {
    if (thumb.dataset.path !== path) return;
    updateThumbChrome(thumb, event.detail.preview);
  });
});

document.addEventListener("preview-measured", (event) => {
  const { path, widthMm, heightMm, lengthMm } = event.detail || {};
  const item = state.items.find((entry) => entry.path === path);
  if (!item) return;
  if (widthMm && !item.widthMm) item.widthMm = widthMm;
  if (heightMm && !item.heightMm) item.heightMm = heightMm;
  if (lengthMm && !item.lengthMm) item.lengthMm = lengthMm;
  document.querySelectorAll(".thumb[data-path]").forEach((thumb) => {
    if (thumb.dataset.path === path) {
      updateThumbChrome(thumb, cachedPreview(path));
    }
  });
  const card = [...document.querySelectorAll(".card")].find(
    (entry) => entry.dataset.path === path,
  );
  const meta = card?.querySelector(".card-meta");
  if (meta) {
    meta.textContent = [
      extensionLabel(item.ext),
      item.widthMm && item.heightMm
        ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
        : t("detail.unknown"),
      formatSize(item.size),
    ].join(" · ");
  }
});
