import { api } from "./api.js";
import {
  state,
  keyOf,
  findItem,
  activeMachine,
  persist,
  baseName,
} from "./state.js";
import { t } from "./i18n.js";
import {
  escapeHtml,
  formatDate,
  formatDateTime,
  formatDuration,
  formatLength,
  formatMm,
  formatSize,
  extensionLabel,
} from "./util.js";
import {
  cachedPreview,
  loadPreview,
  renderPreviewInto,
} from "./preview.js";
import { renderAll, renderGrid } from "./render.js";
import { askConfirm, askText, toast } from "./ui.js";

let detailItem = null;

export function bindDetail() {
  document.getElementById("drawerClose")?.addEventListener("click", closeDrawer);
  document.getElementById("drawerPrint")?.addEventListener("click", () => {
    if (detailItem) exportJobSheet(detailItem);
  });

  const body = document.getElementById("drawerBody");
  body?.addEventListener("change", onFieldChange);
  body?.addEventListener("click", onAction);

  document.addEventListener("preview-loaded", (event) => {
    if (!detailItem) return;
    if (keyOf(event.detail.path) !== keyOf(detailItem.path)) return;
    refreshPreview(detailItem);
  });

  document.addEventListener("preview-measured", (event) => {
    if (!detailItem || keyOf(event.detail.path) !== keyOf(detailItem.path)) {
      return;
    }
    const { lengthMm, widthMm, heightMm } = event.detail;
    if (lengthMm && !detailItem.lengthMm) detailItem.lengthMm = lengthMm;
    if (widthMm && !detailItem.widthMm) detailItem.widthMm = widthMm;
    if (heightMm && !detailItem.heightMm) detailItem.heightMm = heightMm;
    renderMeta(detailItem);
    renderLayers(detailItem);
    renderChecks(detailItem);
  });
}

export function openDetail(path, options = {}) {
  const item = findItem(path);
  if (!item) return;
  if (!options.transient) state.transient = null;
  detailItem = item;
  state.selectedPath = item.path;

  renderDrawer(item);
  const drawer = document.getElementById("drawer");
  const scrim = document.getElementById("scrim");
  drawer.classList.add("open");
  drawer.setAttribute("aria-hidden", "false");
  if (scrim) {
    scrim.classList.remove("hidden");
    requestAnimationFrame(() => scrim.classList.add("visible"));
  }

  const preview = cachedPreview(item.path);
  if (preview) refreshPreview(item, true);
  else
    loadPreview(item.path).then(() => {
      if (detailItem && keyOf(detailItem.path) === keyOf(item.path)) {
        refreshPreview(item);
      }
    });
}

export function closeDrawer() {
  const drawer = document.getElementById("drawer");
  const scrim = document.getElementById("scrim");
  drawer?.classList.remove("open");
  drawer?.setAttribute("aria-hidden", "true");
  if (scrim) {
    scrim.classList.remove("visible");
    window.setTimeout(() => scrim.classList.add("hidden"), 180);
  }
  state.selectedPath = null;
  state.transient = null;
  detailItem = null;
}

function renderDrawer(item) {
  const body = document.getElementById("drawerBody");
  if (!body) return;
  body.dataset.path = item.path;
  document.getElementById("drawerKind").textContent = `${extensionLabel(
    item.ext,
  )} · ${t("detail.kicker")}`;
  document.getElementById("drawerName").textContent = item.name;
  document.getElementById("drawerName").title = item.path;

  const preview = cachedPreview(item.path);
  const dimensions =
    item.widthMm && item.heightMm
      ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
      : t("detail.unknown");

  const collections = state.config?.collections || [];
  const selectedCollection = item.collections?.[0] || "";
  const collectionOptions = [
    `<option value="">—</option>`,
    ...collections.map(
      (collection) =>
        `<option value="${escapeHtml(collection.id)}" ${
          collection.id === selectedCollection ? "selected" : ""
        }>${escapeHtml(collection.name)}</option>`,
    ),
    `<option value="__new">${escapeHtml(t("detail.newCollection"))}</option>`,
  ].join("");

  body.innerHTML = `
    <div class="preview-stage">
      <div class="sheet" id="detailSheet"><div class="thumb-loading">…</div></div>
    </div>
    <div class="preview-ruler">
      <span>0</span>
      <span id="detailRulerMax">${item.widthMm ? `${formatMm(item.widthMm)} mm` : ""}</span>
    </div>

    <div class="meta-grid">
      <div class="meta-cell"><span class="mono-label">${escapeHtml(t("detail.format"))}</span><strong>${escapeHtml(extensionLabel(item.ext))}</strong></div>
      <div class="meta-cell"><span class="mono-label">${escapeHtml(t("detail.size"))}</span><strong>${escapeHtml(formatSize(item.size))}</strong></div>
      <div class="meta-cell"><span class="mono-label">${escapeHtml(t("detail.dimensions"))}</span><strong id="metaDims">${escapeHtml(dimensions)}</strong></div>
      <div class="meta-cell"><span class="mono-label">${escapeHtml(t("detail.modified"))}</span><strong>${escapeHtml(formatDate(item.modified))}</strong></div>
      <div class="meta-cell"><span class="mono-label">${escapeHtml(t("detail.length"))}</span><strong id="metaLength">${escapeHtml(formatLength(item.lengthMm))}</strong></div>
      <div class="meta-cell"><span class="mono-label">${escapeHtml(t("detail.estimate"))}</span><strong id="metaTime">${escapeHtml(formatDuration(estimateSeconds(item)))}</strong></div>
    </div>

    <div class="drawer-section">
      <span class="mono-label">${escapeHtml(t("detail.material"))} · ${escapeHtml(t("detail.collection"))}</span>
      <div class="field-row">
        <label class="field"><span class="mono-label">${escapeHtml(t("detail.material"))}</span>
          <input data-field="material" value="${escapeHtml(item.material || "")}" placeholder="Pappel" />
        </label>
        <label class="field"><span class="mono-label">${escapeHtml(t("detail.thickness"))}</span>
          <input data-field="thickness" type="number" step="0.1" min="0" value="${item.thicknessMm ?? ""}" placeholder="3" />
        </label>
      </div>
      <div class="field-row">
        <label class="field"><span class="mono-label">${escapeHtml(t("detail.collection"))}</span>
          <select data-field="collection">${collectionOptions}</select>
        </label>
        <label class="field"><span class="mono-label">${escapeHtml(t("detail.tags"))}</span>
          <input data-field="tags" value="${escapeHtml((item.tags || []).join(", "))}" placeholder="${escapeHtml(t("detail.tagsHint"))}" />
        </label>
      </div>
    </div>

    <div class="drawer-section">
      <span class="mono-label">${escapeHtml(t("detail.note"))}</span>
      <textarea data-field="note" placeholder="${escapeHtml(t("detail.notePlaceholder"))}">${escapeHtml(item.note || "")}</textarea>
    </div>

    <div class="drawer-section">
      <span class="mono-label">${escapeHtml(t("detail.layers"))}</span>
      <div id="layerTable"></div>
      <p class="path-note hidden" id="fileNote"></p>
    </div>

    <div class="drawer-section">
      <span class="mono-label">${escapeHtml(t("detail.checks"))}</span>
      <ul class="check-list" id="checkList"></ul>
    </div>

    <div class="drawer-buttons">
      <button class="primary-btn" data-action="open" type="button">${escapeHtml(t("detail.openGeneric"))}</button>
      <button class="ghost-btn" data-action="reveal" type="button">${escapeHtml(t("detail.reveal"))}</button>
      <button class="ghost-btn" data-action="rename" type="button">${escapeHtml(t("detail.rename"))}</button>
      <button class="ghost-btn" data-action="move" type="button">${escapeHtml(t("detail.move"))}</button>
      <button class="danger-btn" data-action="trash" type="button">${escapeHtml(t("detail.trash"))}</button>
    </div>
    <div class="drawer-path">${escapeHtml(item.path)}</div>
  `;

  renderMeta(item);
  renderLayers(item);
  renderChecks(item);

  if (preview) {
    paintSheet(item, preview);
  }
}

function paintSheet(item, preview) {
  const sheet = document.getElementById("detailSheet");
  if (!sheet || !preview) return;
  const key = `${item.path}|${preview.widthMm}|${preview.lengthMm}|${preview.kind}`;
  if (sheet.dataset.renderedFor === key) return;
  sheet.dataset.renderedFor = key;
  renderPreviewInto(sheet, preview, item.path);
}

function refreshPreview(item, force = false) {
  const preview = cachedPreview(item.path);
  if (!preview) return;
  if (force) {
    const sheet = document.getElementById("detailSheet");
    if (sheet) delete sheet.dataset.renderedFor;
  }
  paintSheet(item, preview);
  renderMeta(item);
  renderLayers(item);
  renderChecks(item);
  const fileNote = document.getElementById("fileNote");
  if (fileNote) {
    const note = preview.note && preview.kind !== "pdf" ? preview.note : "";
    fileNote.textContent = note;
    fileNote.classList.toggle("hidden", !note);
  }
}

function renderMeta(item) {
  const dims = document.getElementById("metaDims");
  if (dims) {
    dims.textContent =
      item.widthMm && item.heightMm
        ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
        : t("detail.unknown");
  }
  const ruler = document.getElementById("detailRulerMax");
  if (ruler) {
    ruler.textContent = item.widthMm ? `${formatMm(item.widthMm)} mm` : "";
  }
  const length = document.getElementById("metaLength");
  if (length) length.textContent = formatLength(item.lengthMm);
  const time = document.getElementById("metaTime");
  if (time) time.textContent = formatDuration(estimateSeconds(item));
}

function formatNumber(value) {
  return Number(value).toFixed(Number(value) % 1 === 0 ? 0 : 1);
}

function formatInterval(value) {
  const number = Number(value);
  if (!Number.isFinite(number)) return "—";
  if (number > 0 && number < 1) {
    return number.toFixed(2).replace(/0+$/, "").replace(/\.$/, "");
  }
  return formatNumber(number);
}

function renderLayers(item) {
  const container = document.getElementById("layerTable");
  if (!container) return;
  const layers = item.layers || [];
  if (layers.length === 0) {
    container.innerHTML = `<p class="path-note">${
      item.lengthMm
        ? `${escapeHtml(t("detail.svgLength"))}: ${escapeHtml(formatLength(item.lengthMm))}`
        : escapeHtml(t("detail.noLayers"))
    }</p>`;
    return;
  }
  const rows = layers
    .map(
      (layer) => `<tr>
        <td><span class="layer-swatch" style="background:${escapeHtml(
          layer.color || "#1b1a17",
        )}"></span>${escapeHtml(layer.name || `${t("detail.layer")} ${layer.index}`)}</td>
        <td>${layer.speed != null ? formatNumber(layer.speed) : "—"}</td>
        <td>${layer.power != null ? `${formatNumber(layer.power)}${layer.power <= 100 ? " %" : ""}` : "—"}</td>
        <td>${layer.passes ?? "—"}</td>
        <td>${layer.interval != null ? `${formatInterval(layer.interval)} mm` : "—"}</td>
        <td>${layer.lengthMm != null ? formatLength(layer.lengthMm) : "—"}</td>
      </tr>`,
    )
    .join("");
  container.innerHTML = `<table class="layer-table">
    <thead><tr>
      <th>${escapeHtml(t("detail.layer"))}</th>
      <th>${escapeHtml(t("detail.speed"))}</th>
      <th>${escapeHtml(t("detail.power"))}</th>
      <th>${escapeHtml(t("detail.passes"))}</th>
      <th>${escapeHtml(t("detail.interval"))}</th>
      <th>${escapeHtml(t("detail.length"))}</th>
    </tr></thead>
    <tbody>${rows}</tbody>
  </table>`;
}

function estimateSeconds(item) {
  let seconds = 0;
  let known = false;
  for (const layer of item.layers || []) {
    if (layer.lengthMm && layer.speed) {
      seconds += (layer.lengthMm * (layer.passes || 1)) / layer.speed;
      known = true;
    }
  }
  return known ? seconds : null;
}

function renderChecks(item) {
  const list = document.getElementById("checkList");
  if (!list) return;
  const machine = activeMachine();
  const checks = [];

  if (!item.widthMm || !item.heightMm) {
    checks.push({ state: "bad", text: t("check.unknown") });
  } else if (machine) {
    const fits =
      item.widthMm <= machine.widthMm + 0.01 &&
      item.heightMm <= machine.heightMm + 0.01;
    checks.push({
      state: fits ? "ok" : "bad",
      text: t(fits ? "check.fit" : "check.tooBig", {
        machine: machine.name,
        w: formatMm(machine.widthMm),
        h: formatMm(machine.heightMm),
      }),
    });
  }

  if (!item.material) {
    checks.push({ state: "", text: t("check.noMaterial") });
  }

  const preview = cachedPreview(item.path);
  if (preview?.kind === "none") {
    checks.push({
      state: "bad",
      text: preview.error || t("check.noPreview"),
    });
  }

  if (state.items.includes(item)) {
    const count = state.items.filter(
      (entry) => entry.name.toLowerCase() === item.name.toLowerCase(),
    ).length;
    if (count > 1) {
      checks.push({ state: "", text: t("check.duplicate", { n: count }) });
    }
  }

  if (checks.length === 0) {
    checks.push({ state: "ok", text: t("check.ok") });
  }

  list.innerHTML = checks
    .map(
      (check) =>
        `<li class="check ${check.state}">${escapeHtml(check.text)}</li>`,
    )
    .join("");
}

function overrideFor(key) {
  if (!state.config.overrides[key]) {
    state.config.overrides[key] = {
      material: null,
      thicknessMm: null,
      tags: [],
    };
  }
  return state.config.overrides[key];
}

async function onFieldChange(event) {
  const field = event.target.dataset.field;
  if (!field || !detailItem) return;
  const item = detailItem;
  const key = keyOf(item.path);

  if (field === "material") {
    const value = event.target.value.trim();
    item.material = value || null;
    overrideFor(key).material = item.material;
    renderAll();
  } else if (field === "thickness") {
    const value = event.target.value.trim();
    const number = value === "" ? null : Number(value.replace(",", "."));
    item.thicknessMm = Number.isFinite(number) ? number : null;
    overrideFor(key).thicknessMm = item.thicknessMm;
    renderGrid();
  } else if (field === "tags") {
    const tags = event.target.value
      .split(",")
      .map((tag) => tag.trim())
      .filter(Boolean);
    item.tags = tags;
    overrideFor(key).tags = tags;
    renderGrid();
  } else if (field === "note") {
    const value = event.target.value.trim();
    item.note = value || null;
    if (value) state.config.notes[key] = value;
    else delete state.config.notes[key];
    renderGrid();
  } else if (field === "collection") {
    const value = event.target.value;
    if (value === "__new") {
      const name = await askText({
        title: t("detail.newCollection"),
        placeholder: t("detail.collection"),
      });
      if (!name || !name.trim()) {
        renderDrawer(item);
        return;
      }
      const collection = { id: `c${Date.now()}`, name: name.trim() };
      state.config.collections.push(collection);
      setCollection(item, collection.id);
    } else {
      setCollection(item, value || null);
    }
    renderAll();
    renderDrawer(item);
  }

  try {
    await persist();
  } catch (error) {
    toast(String(error?.message || error), true);
  }
}

function setCollection(item, id) {
  const key = keyOf(item.path);
  const current = (state.config.fileCollections[key] || []).filter(
    (entry) => entry !== id,
  );
  const next = id ? [...current, id] : current;
  if (next.length) state.config.fileCollections[key] = next;
  else delete state.config.fileCollections[key];
  item.collections = next;
}

function migratePath(oldPath, newPath) {
  const oldKey = keyOf(oldPath);
  const newKey = keyOf(newPath);
  const config = state.config;
  config.favorites = (config.favorites || []).map((path) =>
    keyOf(path) === oldKey ? newPath : path,
  );
  if (config.notes[oldKey] !== undefined) {
    config.notes[newKey] = config.notes[oldKey];
    delete config.notes[oldKey];
  }
  if (config.overrides[oldKey]) {
    config.overrides[newKey] = config.overrides[oldKey];
    delete config.overrides[oldKey];
  }
  if (config.fileCollections[oldKey]) {
    config.fileCollections[newKey] = config.fileCollections[oldKey];
    delete config.fileCollections[oldKey];
  }
}

async function onAction(event) {
  const button = event.target.closest("[data-action]");
  if (!button || !detailItem) return;
  const action = button.dataset.action;
  const item = detailItem;

  if (action === "open") {
    try {
      await api.openFile(item.path);
      addHistory(item);
      toast(t("detail.openGeneric"));
    } catch (error) {
      toast(String(error?.message || error), true);
    }
    return;
  }

  if (action === "reveal") {
    try {
      await api.revealFile(item.path);
    } catch (error) {
      toast(String(error?.message || error), true);
    }
    return;
  }

  if (action === "rename") {
    const current = baseName(item.path);
    const dot = current.lastIndexOf(".");
    const suggestion = dot > 0 ? current.slice(0, dot) : current;
    const name = await askText({
      title: t("detail.rename"),
      value: suggestion,
    });
    if (!name || !name.trim() || name.trim() === suggestion) return;
    const extension = dot > 0 ? current.slice(dot) : "";
    try {
      const newPath = await api.renameItem(
        item.path,
        `${name.trim()}${extension}`,
      );
      migratePath(item.path, newPath);
      await persist();
      closeDrawer();
      document.dispatchEvent(new CustomEvent("rescan"));
      toast(t("toast.renamed"));
    } catch (error) {
      toast(String(error?.message || error), true);
    }
    return;
  }

  if (action === "move") {
    const folder = await api.pickFolder();
    if (!folder) return;
    try {
      const newPath = await api.moveItem(item.path, folder);
      migratePath(item.path, newPath);
      await persist();
      closeDrawer();
      document.dispatchEvent(new CustomEvent("rescan"));
      toast(t("toast.moved"));
    } catch (error) {
      toast(String(error?.message || error), true);
    }
    return;
  }

  if (action === "trash") {
    const confirmed = await askConfirm({
      title: t("detail.trash"),
      text: item.path,
      okLabel: t("detail.trash"),
    });
    if (!confirmed) return;
    try {
      await api.trashItem(item.path);
      closeDrawer();
      document.dispatchEvent(new CustomEvent("rescan"));
      toast(t("toast.trashed"));
    } catch (error) {
      toast(String(error?.message || error), true);
    }
  }
}

function addHistory(item) {
  const config = state.config;
  const seconds = estimateSeconds(item);
  const entry = {
    path: item.path,
    at: Math.floor(Date.now() / 1000),
    material: item.material || null,
    seconds: seconds ? Math.round(seconds) : null,
  };
  config.history = [
    entry,
    ...(config.history || []).filter(
      (old) => keyOf(old.path) !== keyOf(item.path),
    ),
  ].slice(0, 80);
  persist().catch(() => {});
}

/* ---------- job sheet ---------- */

async function imageForSheet(item) {
  const preview = cachedPreview(item.path);
  if (!preview) return null;
  if (preview.kind === "image" && preview.image) return preview.image;
  const sheet = document.getElementById("detailSheet");
  const svg = sheet?.querySelector("svg");
  if (svg) {
    const clone = svg.cloneNode(true);
    const box = svg.viewBox?.baseVal;
    if (box && box.width) {
      clone.setAttribute("width", String(box.width));
      clone.setAttribute("height", String(box.height));
    }
    clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    const text = new XMLSerializer().serializeToString(clone);
    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
  }
  const canvas = sheet?.querySelector("canvas");
  if (canvas) return canvas.toDataURL("image/png");
  const image = sheet?.querySelector("img");
  return image?.src || null;
}

function drawWrapped(context, text, x, y, maxWidth, lineHeight, maxLines = 3) {
  const words = String(text).split(/\s+/);
  let line = "";
  let lines = 0;
  for (const word of words) {
    const test = line ? `${line} ${word}` : word;
    if (context.measureText(test).width > maxWidth && line) {
      context.fillText(line, x, y + lines * lineHeight);
      lines += 1;
      if (lines >= maxLines) return y + lines * lineHeight;
      line = word;
    } else {
      line = test;
    }
  }
  context.fillText(line, x, y + lines * lineHeight);
  return y + (lines + 1) * lineHeight;
}

export async function exportJobSheet(item) {
  if (!item) return;
  try {
    await document.fonts?.ready;
    const width = 1240;
    const height = 1754;
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext("2d");
    if (!context) return;

    context.fillStyle = "#f1ece2";
    context.fillRect(0, 0, width, height);
    context.strokeStyle = "#1b1a17";
    context.lineWidth = 2;
    context.strokeRect(40, 40, width - 80, height - 80);

    context.fillStyle = "#1b1a17";
    context.font = '500 20px "IBM Plex Mono", monospace';
    context.fillText("LASERBIB", 70, 92);
    context.fillStyle = "#d92c3c";
    context.fillText("JOB-SHEET", 300, 92);

    context.fillStyle = "#1b1a17";
    context.font = '600 42px "IBM Plex Sans", sans-serif';
    const nameEnd = drawWrapped(
      context,
      item.name,
      70,
      168,
      width - 140,
      48,
      2,
    );

    context.font = '400 18px "IBM Plex Mono", monospace';
    context.fillStyle = "#4a463d";
    const lines = [
      `${extensionLabel(item.ext)}   ${formatSize(item.size)}   ${formatDate(item.modified)}`,
      item.widthMm && item.heightMm
        ? `${formatMm(item.widthMm)} × ${formatMm(item.heightMm)} mm`
        : t("detail.unknown"),
      [item.material, item.thicknessMm ? `${formatMm(item.thicknessMm)} mm` : ""]
        .filter(Boolean)
        .join(" · ") || t("check.noMaterial"),
    ];
    let y = nameEnd + 26;
    for (const line of lines) {
      context.fillText(line, 70, y);
      y += 30;
    }

    const imageSource = await imageForSheet(item);
    const boxX = 70;
    const boxY = y + 20;
    const boxW = width - 140;
    const boxH = 640;
    context.fillStyle = "#fcfaf5";
    context.fillRect(boxX, boxY, boxW, boxH);
    context.strokeStyle = "#d8d0c0";
    context.lineWidth = 1;
    context.strokeRect(boxX, boxY, boxW, boxH);

    if (imageSource) {
      await new Promise((resolve) => {
        const image = new Image();
        image.onload = () => {
          const ratio = Math.min(
            (boxW - 40) / image.width,
            (boxH - 40) / image.height,
          );
          const drawW = image.width * ratio;
          const drawH = image.height * ratio;
          context.drawImage(
            image,
            boxX + (boxW - drawW) / 2,
            boxY + (boxH - drawH) / 2,
            drawW,
            drawH,
          );
          resolve();
        };
        image.onerror = resolve;
        image.src = imageSource;
      });
    } else {
      context.fillStyle = "#837c6c";
      context.font = '400 18px "IBM Plex Sans", sans-serif';
      context.fillText(t("detail.noPreviewText"), boxX + 30, boxY + 50);
    }

    let rowY = boxY + boxH + 60;
    context.fillStyle = "#1b1a17";
    context.font = '500 20px "IBM Plex Mono", monospace';
    context.fillText(t("detail.layers"), 70, rowY);
    rowY += 26;
    context.font = '400 16px "IBM Plex Mono", monospace';
    context.fillStyle = "#4a463d";

    const layers = item.layers || [];
    if (layers.length === 0) {
      context.fillText(
        item.lengthMm
          ? `${t("detail.length")}: ${formatLength(item.lengthMm)}`
          : t("detail.unknown"),
        70,
        rowY + 12,
      );
      rowY += 34;
    } else {
      const columns = [70, 300, 430, 560, 680, 840, 1010];
      context.fillStyle = "#837c6c";
      ["Lage", t("detail.speed"), t("detail.power"), t("detail.passes"), t("detail.interval"), t("detail.length")].forEach(
        (label, index) => context.fillText(label, columns[index], rowY),
      );
      rowY += 24;
      context.fillStyle = "#1b1a17";
      for (const layer of layers.slice(0, 10)) {
        context.fillText(String(layer.name || layer.index).slice(0, 22), columns[0], rowY);
        context.fillText(
          layer.speed != null ? formatNumber(layer.speed) : "—",
          columns[1],
          rowY,
        );
        context.fillText(
          layer.power != null ? formatNumber(layer.power) : "—",
          columns[2],
          rowY,
        );
        context.fillText(
          layer.passes != null ? String(layer.passes) : "—",
          columns[3],
          rowY,
        );
        context.fillText(
          layer.interval != null ? `${formatInterval(layer.interval)} mm` : "—",
          columns[4],
          rowY,
        );
        context.fillText(
          layer.lengthMm != null ? formatLength(layer.lengthMm) : "—",
          columns[5],
          rowY,
        );
        rowY += 26;
      }
    }

    const seconds = estimateSeconds(item);
    context.fillStyle = "#1b1a17";
    context.font = '500 18px "IBM Plex Mono", monospace';
    context.fillText(
      `${t("detail.estimate")}: ${formatDuration(seconds)}`,
      70,
      rowY + 30,
    );
    rowY += 60;

    const machine = activeMachine();
    if (machine && item.widthMm && item.heightMm) {
      const fits =
        item.widthMm <= machine.widthMm + 0.01 &&
        item.heightMm <= machine.heightMm + 0.01;
      context.fillStyle = fits ? "#1f7a45" : "#a4202d";
      context.fillText(
        t(fits ? "check.fit" : "check.tooBig", {
          machine: machine.name,
          w: formatMm(machine.widthMm),
          h: formatMm(machine.heightMm),
        }),
        70,
        rowY,
      );
      rowY += 34;
      context.fillStyle = "#1b1a17";
    }

    if (item.note) {
      context.font = '400 17px "IBM Plex Sans", sans-serif';
      context.fillStyle = "#4a463d";
      drawWrapped(context, item.note, 70, rowY + 10, width - 140, 24, 4);
    }

    context.font = '400 14px "IBM Plex Mono", monospace';
    context.fillStyle = "#837c6c";
    context.fillText(formatDateTime(Math.floor(Date.now() / 1000)), 70, height - 70);
    context.textAlign = "right";
    context.fillText(item.path, width - 70, height - 70 - 18);
    context.textAlign = "left";

    const data = canvas.toDataURL("image/png").split(",")[1];
    const suggested = `${baseName(item.path).replace(/\.[^.]+$/, "")}-jobsheet.png`;
    const saved = await api.saveJobSheet(data, suggested);
    if (saved) {
      toast(`${t("detail.print")}: ${baseName(saved)}`);
    }
  } catch (error) {
    toast(String(error?.message || error), true);
  }
}
