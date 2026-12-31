const fields = ["context", "max_new", "kv_type", "decode_kernel", "prefill_kernel", "q6k_chunks", "ssd_path", "ssd_bytes"];
const form = document.getElementById("settings-form");
const save = document.getElementById("save");
const message = document.getElementById("message");
const state = document.getElementById("state");

function show(text, kind) {
  message.textContent = text;
  message.className = kind || "";
}

function fill(values) {
  for (const key of fields) {
    const input = document.getElementById(key);
    if (input && values[key] !== undefined) input.value = values[key];
  }
}

function renderProvenance(provenance) {
  for (const key of fields) {
    const label = document.getElementById(`${key}-source`);
    if (label && provenance[key]) label.textContent = provenance[key];
  }
}

function render(snapshot) {
  fill(snapshot.effective);
  renderProvenance(snapshot.provenance || {});
  document.getElementById("path").textContent = snapshot.path || "unavailable";
  const overrides = snapshot.env_overrides || [];
  document.getElementById("overrides").textContent = overrides.length ? overrides.join(", ") : "none";
  const pending = Boolean(snapshot.restart_required);
  state.textContent = pending ? "restart required" : "effective";
  state.className = pending ? "badge pending" : "badge ready";
}

async function load() {
  try {
    const response = await fetch("/settings/api", { headers: { Accept: "application/json" } });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    render(await response.json());
    show("", "");
  } catch (error) {
    state.textContent = "unavailable";
    show(`Could not load settings: ${error.message}`, "error");
  }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  save.disabled = true;
  show("Saving…", "");
  const body = {};
  for (const key of fields) {
    const input = document.getElementById(key);
    body[key] = input.type === "number" ? Number(input.value) : input.value;
  }
  try {
    const response = await fetch("/settings/api", {
      method: "PUT",
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      body: JSON.stringify(body),
    });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error?.message || `HTTP ${response.status}`);
    state.textContent = "restart required";
    state.className = "badge pending";
    show(`Saved. Restart the service to apply${result.changed?.length ? ` (${result.changed.join(", ")})` : ""}.`, "ok");
  } catch (error) {
    show(`Not saved: ${error.message}`, "error");
  } finally {
    save.disabled = false;
  }
});

load();