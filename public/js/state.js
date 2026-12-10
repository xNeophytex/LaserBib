export const state = {
  config: null,
  items: [],
  previews: new Map(),
  selectedPath: null,
  filter: {
    query: "",
    kind: "all",
    material: "all",
    collection: "all",
    favorites: false,
    recent: false,
  },
  sort: "name",
  missingFolders: [],
  transient: null,
  scanning: false,
};

export function keyOf(path) {
  return String(path || "")
    .replace(/\//g, "\\")
    .toLowerCase();
}

export function baseName(path) {
  const parts = String(path || "").split(/[\\/]/);
  return parts[parts.length - 1] || "";
}

export function folderName(path) {
  const parts = String(path || "").split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || path;
}

export function findItem(path) {
  const key = keyOf(path);
  return (
    state.items.find((item) => keyOf(item.path) === key) ||
    (state.transient && keyOf(state.transient.path) === key
      ? state.transient
      : null)
  );
}

export function activeMachine() {
  const config = state.config;
  if (!config) return null;
  return (
    config.machines?.find((machine) => machine.id === config.activeMachine) ||
    config.machines?.[0] ||
    null
  );
}

export function itemMaterial(item) {
  return item?.material || "";
}

export function allMaterials() {
  const values = new Set();
  for (const item of state.items) {
    if (item.material) values.add(item.material);
  }
  return [...values].sort((a, b) => a.localeCompare(b, "de"));
}

export function collectionName(id) {
  return (
    state.config?.collections?.find((collection) => collection.id === id)
      ?.name || id
  );
}

export async function persist() {
  if (!state.config) return;
  await window.__TAURI__.core.invoke("save_config", {
    config: state.config,
  });
}
