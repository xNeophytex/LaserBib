import { api, currentWindow, listen } from "./js/api.js";
import { state, persist, keyOf } from "./js/state.js";
import { t, setLanguage, applyTranslations } from "./js/i18n.js";
import { applyLook, toast } from "./js/ui.js";
import { renderAll, renderGrid } from "./js/render.js";
import { openDetail, closeDrawer, bindDetail } from "./js/detail.js";
import { bindSettings, openSettings } from "./js/settings.js";
import { debounce } from "./js/util.js";

let scanning = false;

async function boot() {
  try {
    state.config = await api.getConfig();
  } catch (error) {
    toast(String(error?.message || error), true);
    return;
  }

  applyLook(state.config);
  setLanguage(state.config.language || "de");
  applyTranslations();
  state.sort = state.config.sort || "name";

  bindDetail();
  bindSettings();
  bindUi();
  bindDrop();
  syncControls();
  updateFolderLabel();
  loadConfigPath();
  await scan();
}

function syncControls() {
  document.getElementById("sortSelect").value = state.sort;
  document.getElementById("kindFilter").value = state.filter.kind;
  document.querySelectorAll(".view-btn").forEach((button) => {
    button.classList.toggle(
      "active",
      button.dataset.view === (state.config.view || "grid"),
    );
  });
}

function bindUi() {
  document.querySelectorAll("[data-win]").forEach((button) => {
    button.addEventListener("click", async () => {
      const win = currentWindow();
      if (!win) return;
      try {
        if (button.dataset.win === "minimize") await win.minimize();
        else if (button.dataset.win === "maximize") await win.toggleMaximize();
        else await win.close();
      } catch {
        // window API not available
      }
    });
  });

  document.getElementById("themeToggle")?.addEventListener("click", () => {
    state.config.theme = state.config.theme === "dark" ? "light" : "dark";
    applyLook(state.config);
    persist().catch(() => {});
  });

  const search = document.getElementById("searchInput");
  search?.addEventListener(
    "input",
    debounce(() => {
      state.filter.query = search.value;
      renderGrid();
    }, 110),
  );

  document.getElementById("collectionChips")?.addEventListener("click", (event) => {
    const chip = event.target.closest("[data-chip]");
    if (!chip) return;
    const kind = chip.dataset.chip;
    const filter = state.filter;
    if (kind === "all") {
      filter.collection = "all";
      filter.favorites = false;
      filter.recent = false;
    } else if (kind === "favorites") {
      filter.favorites = !filter.favorites;
      filter.recent = false;
      filter.collection = "all";
    } else if (kind === "recent") {
      filter.recent = !filter.recent;
      filter.favorites = false;
      filter.collection = "all";
    } else if (kind === "collection") {
      const id = chip.dataset.id;
      filter.collection = filter.collection === id ? "all" : id;
      filter.favorites = false;
      filter.recent = false;
    }
    renderAll();
  });

  document.getElementById("kindFilter")?.addEventListener("change", (event) => {
    state.filter.kind = event.target.value;
    renderGrid();
  });

  document.getElementById("materialFilter")?.addEventListener("change", (event) => {
    state.filter.material = event.target.value;
    renderGrid();
  });

  document.getElementById("sortSelect")?.addEventListener("change", (event) => {
    state.sort = event.target.value;
    state.config.sort = state.sort;
    persist().catch(() => {});
    renderGrid();
  });

  document.querySelectorAll(".view-btn").forEach((button) => {
    button.addEventListener("click", () => {
      state.config.view = button.dataset.view;
      syncControls();
      persist().catch(() => {});
      renderGrid();
    });
  });

  document.getElementById("folderBtn")?.addEventListener("click", openSettings);
  document.getElementById("emptyAdd")?.addEventListener("click", openSettings);
  document.getElementById("scrim")?.addEventListener("click", closeDrawer);

  const grid = document.getElementById("grid");
  grid?.addEventListener("click", async (event) => {
    const star = event.target.closest("[data-star]");
    if (star) {
      event.stopPropagation();
      await toggleFavorite(star.dataset.star);
      return;
    }
    const card = event.target.closest(".card");
    if (card?.dataset.path) openDetail(card.dataset.path);
  });
  grid?.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    const card = event.target.closest(".card");
    if (card?.dataset.path) openDetail(card.dataset.path);
  });

  document.addEventListener("keydown", (event) => {
    if (event.ctrlKey && event.key.toLowerCase() === "f") {
      event.preventDefault();
      search?.focus();
      search?.select();
      return;
    }
    if (event.key !== "Escape") return;
    const settings = document.getElementById("settings");
    if (settings && !settings.classList.contains("hidden")) {
      settings.classList.add("hidden");
      settings.setAttribute("aria-hidden", "true");
      return;
    }
    if (document.getElementById("drawer")?.classList.contains("open")) {
      closeDrawer();
      return;
    }
    if (search?.value) {
      search.value = "";
      state.filter.query = "";
      renderGrid();
    }
  });

  document.addEventListener("rescan", () => {
    scan();
  });
}

async function toggleFavorite(path) {
  const favoriteKey = keyOf(path);
  const favorites = state.config.favorites || [];
  const index = favorites.findIndex((entry) => keyOf(entry) === favoriteKey);
  if (index >= 0) favorites.splice(index, 1);
  else favorites.push(path);
  state.config.favorites = favorites;
  try {
    await persist();
  } catch (error) {
    toast(String(error?.message || error), true);
  }
  renderGrid();
}

function normalizeItem(item) {
  return {
    ...item,
    widthMm: item.widthMm ?? null,
    heightMm: item.heightMm ?? null,
    thicknessMm: item.thicknessMm ?? null,
    layers: item.layers || [],
    tags: item.tags || [],
    collections: item.collections || [],
    favorite: Boolean(item.favorite),
  };
}

async function scan() {
  if (scanning) return;
  scanning = true;
  setStatus(t("status.scanning"));
  try {
    const [items, missing] = await Promise.all([
      api.scanLibrary(),
      api.missingFolders(),
    ]);
    state.items = items.map(normalizeItem);
    state.missingFolders = missing;
    renderAll();
    updateFolderLabel();
    setStatus(t("status.ready"));
    if (missing.length > 0) {
      toast(`${t("folder.missing")}: ${missing.length}`, true);
    }
  } catch (error) {
    setStatus(t("status.ready"));
    toast(`${t("toast.scanFailed")}: ${error?.message || error}`, true);
  } finally {
    scanning = false;
  }
}

function updateFolderLabel() {
  const label = document.getElementById("folderName");
  const button = document.getElementById("folderBtn");
  if (!label) return;
  const folders = state.config?.folders || [];
  if (folders.length === 0) {
    label.textContent = t("folder.none");
    if (button) button.title = t("folder.add");
    return;
  }
  const first = folders[0].split(/[\\/]/).filter(Boolean).pop() || folders[0];
  label.textContent =
    folders.length > 1 ? `${first} +${folders.length - 1}` : first;
  if (button) button.title = folders.join("\n");
  if (state.missingFolders.length > 0) {
    label.textContent += " !";
  }
}

function setStatus(text) {
  const element = document.getElementById("statusText");
  if (element) element.textContent = text;
}

async function loadConfigPath() {
  try {
    const path = await api.configLocation();
    const element = document.getElementById("pathInfo");
    if (element) {
      element.textContent = path;
      element.title = path;
    }
  } catch {
    // optional
  }
}

async function bindDrop() {
  if (!window.__TAURI__?.event) return;
  const overlay = document.getElementById("dropOverlay");
  const show = () => overlay?.classList.remove("hidden");
  const hide = () => overlay?.classList.add("hidden");

  await listen("tauri://drag-enter", show);
  await listen("tauri://drag-over", show);
  await listen("tauri://drag-leave", hide);
  await listen("tauri://drag-drop", async (event) => {
    hide();
    const paths = event.payload?.paths || [];
    const supported = paths.filter((path) =>
      /\.(svg|dxf|lbrn2?|pdf|ai|plt|hpgl|nc|gcode|tap|ngc|png|jpe?g|bmp|webp)$/i.test(
        path,
      ),
    );
    if (supported.length === 0) {
      toast(t("toast.unsupported"), true);
      return;
    }
    try {
      const item = await api.inspectFile(supported[0]);
      if (!item) {
        toast(t("toast.unsupported"), true);
        return;
      }
      state.transient = normalizeItem(item);
      openDetail(item.path, { transient: true });
    } catch (error) {
      toast(String(error?.message || error), true);
    }
  });
}

boot();
