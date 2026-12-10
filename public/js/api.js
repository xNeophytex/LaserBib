const tauri = window.__TAURI__;

function invoke(command, args) {
  if (!tauri?.core?.invoke) {
    return Promise.reject(new Error("Tauri ist nicht verfügbar"));
  }
  return tauri.core.invoke(command, args);
}

export const api = {
  getConfig: () => invoke("get_config"),
  saveConfig: (config) => invoke("save_config", { config }),
  pickFolder: () => invoke("pick_folder"),
  scanLibrary: () => invoke("scan_library"),
  inspectFile: (path) => invoke("inspect_file", { path }),
  loadPreview: (path) => invoke("load_preview", { path }),
  openFile: (path) => invoke("open_file", { path }),
  revealFile: (path) => invoke("reveal_file", { path }),
  openFolder: (path) => invoke("open_folder", { path }),
  openConfigFolder: () => invoke("open_config_folder"),
  renameItem: (path, newName) => invoke("rename_item", { path, newName }),
  moveItem: (path, targetDir) => invoke("move_item", { path, targetDir }),
  trashItem: (path) => invoke("trash_item", { path }),
  missingFolders: () => invoke("missing_folders"),
  clearCache: () => invoke("clear_cache"),
  setAutostart: (enabled) => invoke("set_autostart", { enabled }),
  readFileBase64: (path, limit) =>
    invoke("read_file_base64", { path, limit }),
  configLocation: () => invoke("config_location"),
  saveJobSheet: (data, suggested) =>
    invoke("save_job_sheet", { data, suggested }),
};

export function currentWindow() {
  return tauri?.window?.getCurrentWindow?.();
}

export function listen(event, handler) {
  return tauri?.event?.listen?.(event, handler);
}
