import { t } from "./i18n.js";

export function toast(message, isError = false) {
  const element = document.getElementById("toast");
  if (!element) return;
  element.textContent = message;
  element.classList.remove("hidden");
  element.classList.toggle("error", Boolean(isError));
  window.clearTimeout(toast.timer);
  toast.timer = window.setTimeout(() => {
    element.classList.add("hidden");
  }, 2800);
}

function dialogParts() {
  const dialog = document.getElementById("dialog");
  return {
    dialog,
    title: document.getElementById("dialogTitle"),
    text: document.getElementById("dialogText"),
    input: document.getElementById("dialogInput"),
    ok: dialog?.querySelector('button[value="ok"]'),
  };
}

function openDialog({ title, text = "", value = "", placeholder = "", input = true, okLabel }) {
  return new Promise((resolve) => {
    const parts = dialogParts();
    if (!parts.dialog) {
      resolve(null);
      return;
    }
    parts.title.textContent = title;
    parts.text.textContent = text;
    parts.text.classList.toggle("hidden", !text);
    parts.input.classList.toggle("hidden", !input);
    parts.input.value = value;
    parts.input.placeholder = placeholder;
    parts.ok.textContent = okLabel || t("btn.ok");
    parts.dialog.returnValue = "";

    const onKey = (event) => {
      if (event.key === "Enter" && input) {
        event.preventDefault();
        parts.dialog.returnValue = "ok";
        parts.dialog.close();
      }
    };
    parts.input.onkeydown = onKey;

    const onClose = () => {
      parts.dialog.removeEventListener("close", onClose);
      resolve(parts.dialog.returnValue === "ok" ? (input ? parts.input.value : true) : null);
    };
    parts.dialog.addEventListener("close", onClose);
    parts.dialog.showModal();
    if (input) {
      window.setTimeout(() => {
        parts.input.focus();
        parts.input.select();
      }, 40);
    }
  });
}

export function askText({ title, text, value, placeholder }) {
  return openDialog({ title, text, value, placeholder, input: true });
}

export function askConfirm({ title, text, okLabel }) {
  return openDialog({
    title,
    text,
    input: false,
    okLabel: okLabel || t("btn.ok"),
  }).then((result) => result === true);
}

export function applyLook(config) {
  if (!config) return;
  document.documentElement.dataset.theme =
    config.theme === "dark" ? "dark" : "light";
  const scale = Math.min(1.3, Math.max(0.85, (config.fontSize || 100) / 100));
  document.documentElement.style.setProperty("--font-scale", String(scale));
}
