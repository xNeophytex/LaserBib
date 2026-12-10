import { api } from "./api.js";
import { state, persist } from "./state.js";
import { t, setLanguage, applyTranslations } from "./i18n.js";
import { escapeHtml } from "./util.js";
import { applyLook, askConfirm, toast } from "./ui.js";
import { renderAll, renderGrid } from "./render.js";

const REPO = "xNeophytex/LaserBib";
const APP_VERSION = "0.1.0";

let bound = false;

export function bindSettings() {
  if (bound) return;
  bound = true;
  document
    .getElementById("settingsBtn")
    ?.addEventListener("click", () => openSettings());
  document
    .getElementById("settingsClose")
    ?.addEventListener("click", closeSettings);
  const body = document.getElementById("settingsBody");
  body?.addEventListener("change", onSettingChange);
  body?.addEventListener("click", onSettingsClick);
  document.getElementById("settings")?.addEventListener("click", (event) => {
    if (event.target.id === "settings") closeSettings();
  });
}

export function openSettings() {
  if (!state.config) return;
  renderSettings();
  const sheet = document.getElementById("settings");
  sheet.classList.remove("hidden");
  sheet.setAttribute("aria-hidden", "false");
}

export function closeSettings() {
  const sheet = document.getElementById("settings");
  sheet.classList.add("hidden");
  sheet.setAttribute("aria-hidden", "true");
}

async function save() {
  try {
    await persist();
  } catch (error) {
    toast(String(error?.message || error), true);
  }
}

function renderSettings() {
  const body = document.getElementById("settingsBody");
  if (!body || !state.config) return;
  const config = state.config;

  const folderRows = (config.folders || [])
    .map(
      (folder, index) => `<div class="folder-row ${
        state.missingFolders.some(
          (missing) =>
            missing.toLowerCase() === String(folder).toLowerCase(),
        )
          ? "missing"
          : ""
      }"><span title="${escapeHtml(folder)}">${escapeHtml(folder)}</span>
      <button type="button" data-action="remove-folder" data-index="${index}" title="${escapeHtml(
        t("folder.remove"),
      )}">✕</button></div>`,
    )
    .join("");
  const excludedRows = (config.excluded || [])
    .map(
      (folder, index) => `<div class="folder-row"><span title="${escapeHtml(
        folder,
      )}">${escapeHtml(folder)}</span>
      <button type="button" data-action="remove-excluded" data-index="${index}" title="${escapeHtml(
        t("folder.remove"),
      )}">✕</button></div>`,
    )
    .join("");

  const machineRows = (config.machines || [])
    .map(
      (machine) => `<div class="machine-grid">
        <input data-machine="${escapeHtml(machine.id)}" data-field="name" value="${escapeHtml(
          machine.name,
        )}" />
        <input data-machine="${escapeHtml(machine.id)}" data-field="widthMm" type="number" step="1" min="1" value="${machine.widthMm}" />
        <input data-machine="${escapeHtml(machine.id)}" data-field="heightMm" type="number" step="1" min="1" value="${machine.heightMm}" />
        <button type="button" class="active-dot ${
          config.activeMachine === machine.id ? "on" : ""
        }" data-action="activate-machine" data-id="${escapeHtml(
          machine.id,
        )}" title="${escapeHtml(t("settings.active"))}"></button>
        <button type="button" class="folder-row" style="border:0;background:transparent;padding:0" data-action="delete-machine" data-id="${escapeHtml(
          machine.id,
        )}" title="${escapeHtml(t("btn.delete"))}">✕</button>
      </div>`,
    )
    .join("");

  body.innerHTML = `
    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.folders"))}</span>
      <div class="folder-list">${
        folderRows ||
        `<p class="path-note">${escapeHtml(t("settings.noFolders"))}</p>`
      }</div>
      <button class="ghost-btn" type="button" data-action="add-folder">+ ${escapeHtml(
        t("settings.addFolder"),
      )}</button>
      <p class="path-note">${escapeHtml(t("settings.foldersHint"))}</p>
    </section>

    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.excluded"))}</span>
      <div class="folder-list">${excludedRows}</div>
      <button class="ghost-btn" type="button" data-action="add-excluded">+ ${escapeHtml(
        t("settings.addExcluded"),
      )}</button>
    </section>

    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.machines"))}</span>
      <div class="machine-grid">
        <span class="mono-label">${escapeHtml(t("settings.machineName"))}</span>
        <span class="mono-label">${escapeHtml(t("settings.width"))}</span>
        <span class="mono-label">${escapeHtml(t("settings.height"))}</span>
        <span></span><span></span>
      </div>
      ${machineRows}
      <button class="ghost-btn" type="button" data-action="add-machine" style="margin-top:8px">+ ${escapeHtml(
        t("settings.addMachine"),
      )}</button>
    </section>

    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.appearance"))}</span>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.theme"))}</strong></div>
        <select data-setting="theme">
          <option value="light" ${
            config.theme !== "dark" ? "selected" : ""
          }>${escapeHtml(t("settings.light"))}</option>
          <option value="dark" ${
            config.theme === "dark" ? "selected" : ""
          }>${escapeHtml(t("settings.dark"))}</option>
        </select>
      </div>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.fontSize"))}</strong></div>
        <select data-setting="fontSize">
          <option value="90" ${config.fontSize === 90 ? "selected" : ""}>${escapeHtml(
            t("settings.fontNormal"),
          )}</option>
          <option value="100" ${config.fontSize === 100 ? "selected" : ""}>100 %</option>
          <option value="112" ${config.fontSize === 112 ? "selected" : ""}>${escapeHtml(
            t("settings.fontLarge"),
          )}</option>
          <option value="125" ${config.fontSize === 125 ? "selected" : ""}>${escapeHtml(
            t("settings.fontXLarge"),
          )}</option>
        </select>
      </div>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.language"))}</strong></div>
        <select data-setting="language">
          <option value="de" ${config.language === "de" ? "selected" : ""}>Deutsch</option>
          <option value="en" ${config.language === "en" ? "selected" : ""}>English</option>
        </select>
      </div>
    </section>

    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.behavior"))}</span>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.tray"))}</strong></div>
        <button class="switch ${config.tray ? "on" : ""}" type="button" data-action="toggle-tray" aria-label="${escapeHtml(
          t("settings.tray"),
        )}"></button>
      </div>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.autostart"))}</strong></div>
        <button class="switch ${config.autostart ? "on" : ""}" type="button" data-action="toggle-autostart" aria-label="${escapeHtml(
          t("settings.autostart"),
        )}"></button>
      </div>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.cache"))}</strong></div>
        <button class="ghost-btn" type="button" data-action="clear-cache">${escapeHtml(
          t("settings.clearCache"),
        )}</button>
      </div>
    </section>

    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.paths"))}</span>
      <p class="path-note" id="configPath"></p>
      <div class="setting-row">
        <div class="setting-text"><strong>${escapeHtml(t("settings.version"))}</strong><span>0.1.0</span></div>
        <button class="ghost-btn" type="button" data-action="open-config">${escapeHtml(
          t("settings.openFolder"),
        )}</button>
      </div>
    </section>

    <section class="settings-group">
      <span class="mono-label">${escapeHtml(t("settings.updates"))}</span>
      <div class="setting-row">
        <div class="setting-text"><strong>LaserBib ${APP_VERSION}</strong><span id="updateNote" class="path-note"></span></div>
        <button class="ghost-btn" type="button" data-action="check-update">${escapeHtml(
          t("settings.checkUpdates"),
        )}</button>
      </div>
    </section>
  `;

  api
    .configLocation()
    .then((path) => {
      const element = document.getElementById("configPath");
      if (element) element.textContent = path;
    })
    .catch(() => {});
}

async function onSettingChange(event) {
  const element = event.target;
  const config = state.config;
  if (!config) return;

  if (element.dataset.machine) {
    const machine = config.machines.find(
      (entry) => entry.id === element.dataset.machine,
    );
    if (!machine) return;
    const field = element.dataset.field;
    if (field === "name") {
      machine.name = element.value.trim() || machine.name;
    } else if (field === "widthMm" || field === "heightMm") {
      const value = Number(element.value);
      if (Number.isFinite(value) && value > 0) machine[field] = value;
    }
    await save();
    renderGrid();
    return;
  }

  const setting = element.dataset.setting;
  if (!setting) return;

  if (setting === "fontSize") {
    config.fontSize = Number(element.value) || 100;
    applyLook(config);
  } else if (setting === "theme") {
    config.theme = element.value === "dark" ? "dark" : "light";
    applyLook(config);
  } else if (setting === "language") {
    config.language = element.value === "en" ? "en" : "de";
    setLanguage(config.language);
    applyTranslations();
  }

  await save();

  if (setting === "language") {
    renderSettings();
    renderAll();
  }
}

async function onSettingsClick(event) {
  const button = event.target.closest("[data-action]");
  if (!button) return;
  const action = button.dataset.action;
  const config = state.config;

  if (action === "add-folder") {
    const folder = await api.pickFolder();
    if (!folder) return;
    if (!config.folders.some((entry) => entry.toLowerCase() === folder.toLowerCase())) {
      config.folders.push(folder);
    }
    await save();
    renderSettings();
    document.dispatchEvent(new CustomEvent("rescan"));
    toast(t("toast.folderAdded"));
    return;
  }

  if (action === "remove-folder") {
    const index = Number(button.dataset.index);
    const folder = config.folders[index];
    if (folder === undefined) return;
    config.folders.splice(index, 1);
    await save();
    renderSettings();
    document.dispatchEvent(new CustomEvent("rescan"));
    toast(t("toast.folderRemoved"));
    return;
  }

  if (action === "add-excluded") {
    const folder = await api.pickFolder();
    if (!folder) return;
    config.excluded = config.excluded || [];
    config.excluded.push(folder);
    await save();
    renderSettings();
    document.dispatchEvent(new CustomEvent("rescan"));
    return;
  }

  if (action === "remove-excluded") {
    const index = Number(button.dataset.index);
    config.excluded.splice(index, 1);
    await save();
    renderSettings();
    document.dispatchEvent(new CustomEvent("rescan"));
    return;
  }

  if (action === "add-machine") {
    const id = `m${Date.now()}`;
    config.machines.push({
      id,
      name: `Maschine ${config.machines.length + 1}`,
      widthMm: 400,
      heightMm: 400,
    });
    if (!config.activeMachine) config.activeMachine = id;
    await save();
    renderSettings();
    renderGrid();
    return;
  }

  if (action === "delete-machine") {
    const id = button.dataset.id;
    const machine = config.machines.find((entry) => entry.id === id);
    if (!machine) return;
    const confirmed = await askConfirm({
      title: t("settings.machines"),
      text: machine.name,
      okLabel: t("btn.delete"),
    });
    if (!confirmed) return;
    config.machines = config.machines.filter((entry) => entry.id !== id);
    if (config.activeMachine === id) {
      config.activeMachine = config.machines[0]?.id || null;
    }
    await save();
    renderSettings();
    renderGrid();
    return;
  }

  if (action === "activate-machine") {
    config.activeMachine = button.dataset.id;
    await save();
    renderSettings();
    renderGrid();
    return;
  }

  if (action === "toggle-tray") {
    config.tray = !config.tray;
    button.classList.toggle("on", config.tray);
    await save();
    return;
  }

  if (action === "toggle-autostart") {
    const next = !config.autostart;
    try {
      await api.setAutostart(next);
      config.autostart = next;
      button.classList.toggle("on", next);
      await save();
      toast(t("toast.autostart"));
    } catch (error) {
      toast(String(error?.message || error), true);
    }
    return;
  }

  if (action === "clear-cache") {
    try {
      await api.clearCache();
      state.previews.clear();
      renderGrid();
      toast(t("toast.cacheCleared"));
    } catch (error) {
      toast(String(error?.message || error), true);
    }
    return;
  }

  if (action === "check-update") {
    const note = document.getElementById("updateNote");
    if (note) note.textContent = t("settings.checking");
    try {
      const response = await fetch(
        `https://api.github.com/repos/${REPO}/releases/latest`,
        { headers: { Accept: "application/vnd.github+json" } },
      );
      if (response.status === 404) {
        if (note) note.textContent = t("settings.noRelease");
        return;
      }
      if (!response.ok) throw new Error(`GitHub ${response.status}`);
      const release = await response.json();
      const tag = String(release.tag_name || "").replace(/^v/i, "");
      if (compareVersions(tag, APP_VERSION) > 0) {
        if (note) {
          note.textContent = t("settings.updateAvailable", { version: tag }) + " ";
          const link = document.createElement("a");
          link.href = "#";
          link.textContent = t("settings.download");
          link.addEventListener("click", (event) => {
            event.preventDefault();
            api.openFile(release.html_url).catch(() => {});
          });
          note.append(link);
        }
      } else if (note) {
        note.textContent = t("settings.upToDate");
      }
    } catch (error) {
      if (note) note.textContent = t("settings.updateError");
    }
    return;
  }

  if (action === "open-config") {
    try {
      await api.openConfigFolder();
    } catch (error) {
      toast(String(error?.message || error), true);
    }
  }
}

function compareVersions(a, b) {
  const left = String(a).split(/[.-]/).map((part) => Number.parseInt(part, 10) || 0);
  const right = String(b).split(/[.-]/).map((part) => Number.parseInt(part, 10) || 0);
  const length = Math.max(left.length, right.length);
  for (let i = 0; i < length; i += 1) {
    const diff = (left[i] || 0) - (right[i] || 0);
    if (diff !== 0) return diff;
  }
  return 0;
}
