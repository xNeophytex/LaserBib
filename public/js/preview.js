import { api } from "./api.js";
import { state, keyOf, findItem } from "./state.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./util.js";

const pending = new Map();
const queue = [];
let active = 0;
const MAX_PARALLEL = 3;

function schedule(task) {
  return new Promise((resolve, reject) => {
    queue.push({ task, resolve, reject });
    pump();
  });
}

function pump() {
  while (active < MAX_PARALLEL && queue.length > 0) {
    const job = queue.shift();
    active += 1;
    job
      .task()
      .then(job.resolve, job.reject)
      .finally(() => {
        active -= 1;
        pump();
      });
  }
}

export function cachedPreview(path) {
  return state.previews.get(keyOf(path)) || null;
}

export function loadPreview(path) {
  const key = keyOf(path);
  if (state.previews.has(key)) {
    return Promise.resolve(state.previews.get(key));
  }
  if (pending.has(key)) return pending.get(key);

  const promise = schedule(() => api.loadPreview(path))
    .then((preview) => {
      state.previews.set(key, preview);
      pending.delete(key);
      applyPreviewData(path, preview);
      document.dispatchEvent(
        new CustomEvent("preview-loaded", { detail: { path, preview } }),
      );
      return preview;
    })
    .catch((error) => {
      pending.delete(key);
      const failed = {
        kind: "none",
        error: String(error?.message || error),
        cached: false,
      };
      state.previews.set(key, failed);
      document.dispatchEvent(
        new CustomEvent("preview-loaded", { detail: { path, preview: failed } }),
      );
      return failed;
    });

  pending.set(key, promise);
  return promise;
}

function applyPreviewData(path, preview) {
  const item = findItem(path);
  if (!item) return;
  if (preview.widthMm && !item.widthMm) item.widthMm = preview.widthMm;
  if (preview.heightMm && !item.heightMm) item.heightMm = preview.heightMm;
  if (preview.layers?.length) item.layers = preview.layers;
  if (preview.lengthMm) item.lengthMm = preview.lengthMm;
}

export async function renderPreviewInto(container, preview, path, options = {}) {
  container.innerHTML = "";
  if (!preview || preview.kind === "none") {
    const message =
      preview?.error || t("detail.noPreviewText");
    container.innerHTML = `<div class="thumb-placeholder">${escapeHtml(message)}</div>`;
    return;
  }

  if (preview.kind === "svg" && preview.svg) {
    container.innerHTML = preview.svg;
    const svg = container.querySelector("svg");
    if (svg) {
      svg.removeAttribute("width");
      svg.removeAttribute("height");
      svg.style.width = "100%";
      svg.style.height = "100%";
      svg.style.maxHeight = "100%";
      svg.style.overflow = "visible";
    }
    if (!options.compact && !preview.lengthMm) {
      measureSvg(svg, preview, path);
    }
    return;
  }

  if (preview.kind === "image" && preview.image) {
    const img = document.createElement("img");
    img.src = preview.image;
    img.alt = "";
    img.draggable = false;
    container.appendChild(img);
    return;
  }

  if (preview.kind === "pdf") {
    await renderPdf(container, path);
    return;
  }

  container.innerHTML = `<div class="thumb-placeholder">${escapeHtml(
    preview.error || t("card.noPreview"),
  )}</div>`;
}

function measureSvg(svg, preview, path) {
  if (!svg || !preview.widthMm) return;
  const box = svg.viewBox?.baseVal;
  const viewWidth = box && box.width ? box.width : preview.widthMm;
  if (!viewWidth) return;
  let units = 0;
  svg.querySelectorAll("path,line,polyline,polygon,circle,ellipse,rect").forEach((element) => {
    try {
      if (typeof element.getTotalLength === "function") {
        units += element.getTotalLength();
      }
    } catch {
      // ignore elements without geometry
    }
  });
  if (units <= 0) return;
  const lengthMm = units * (preview.widthMm / viewWidth);
  document.dispatchEvent(
    new CustomEvent("preview-measured", {
      detail: { path, lengthMm },
    }),
  );
}

let pdfjsPromise = null;

async function loadPdfjs() {
  if (!pdfjsPromise) {
    pdfjsPromise = import("../vendor/pdfjs/pdf.min.js").then((module) => {
      module.GlobalWorkerOptions.workerSrc = new URL(
        "../vendor/pdfjs/pdf.worker.min.js",
        import.meta.url,
      ).toString();
      return module;
    });
  }
  return pdfjsPromise;
}

function base64ToBytes(base64) {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

async function renderPdf(container, path) {
  try {
    const pdfjs = await loadPdfjs();
    const base64 = await api.readFileBase64(path, 80 * 1024 * 1024);
    const document_ = await pdfjs.getDocument({ data: base64ToBytes(base64) })
      .promise;
    const page = await document_.getPage(1);
    const base = page.getViewport({ scale: 1 });
    const widthMm = (base.width * 25.4) / 72;
    const heightMm = (base.height * 25.4) / 72;
    const scale = Math.min(2.2, 1500 / base.width);
    const viewport = page.getViewport({ scale });
    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    const context = canvas.getContext("2d");
    context.fillStyle = "#ffffff";
    context.fillRect(0, 0, canvas.width, canvas.height);
    await page.render({ canvasContext: context, viewport }).promise;
    const image = document.createElement("img");
    image.src = canvas.toDataURL("image/png");
    image.alt = "";
    image.draggable = false;
    container.innerHTML = "";
    container.appendChild(image);
    document.dispatchEvent(
      new CustomEvent("preview-measured", {
        detail: { path, widthMm, heightMm },
      }),
    );
  } catch {
    container.innerHTML = `<div class="thumb-placeholder">${escapeHtml(
      t("detail.pdfError"),
    )}</div>`;
  }
}
