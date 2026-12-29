const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = (s, r = document) => r.querySelector(s);
/** h("div.item", {onclick}, child, "text"): text is always text, never markup. */
function h(tag, props, ...kids) {
  const [name, ...cls] = tag.split("."), e = document.createElement(name);
  if (cls.length) e.className = cls.join(" ");
  for (const [k, v] of Object.entries(props || {})) {
    if (k in e && !k.startsWith("aria")) e[k] = v; else if (v !== null && v !== false) e.setAttribute(k, v);
  }
  e.append(...kids.flat().filter(k => k != null));
  return e;
}
let S, page = "home", toastTimer;
const KEYS = { "ctrl+win": ["Ctrl", "Win"], "right-alt": ["Right Alt"], "right-ctrl": ["Right Ctrl"], f8: ["F8"] };
const keyCaps = () => KEYS[S.settings.hotkey].flatMap((k, i) => i ? [" + ", h("kbd", {}, k)] : [h("kbd", {}, k)]);
const keyText = () => KEYS[S.settings.hotkey].join(" + ");

function toast(text, bad) {
  const t = $("#toast");
  t.textContent = text; t.className = bad ? "bad" : ""; t.hidden = false;
  clearTimeout(toastTimer); toastTimer = setTimeout(() => t.hidden = true, bad ? 6000 : 2200);
}
async function call(cmd, args) {
  try { return await invoke(cmd, args); } catch (e) { toast(String(e), true); throw e; }
}
async function save(change) {
  S.settings = { ...S.settings, ...change };
  await call("save_settings", { settings: S.settings });
}

// ---- Home
const LANGS = [
  ["auto", "Auto", "Speak any mix. English stays English, Hindi comes out in Hindi, and a mix comes out as Hinglish.", "Actually, mujhe lagta hai ki testing abhi pending hai."],
  ["english", "English", "Clean English, whatever your accent.", "Could you please confirm the payment date?"],
  ["hinglish", "Hinglish", "Hindi and English together, in Roman letters.", "Yaar, kal ki meeting cancel ho gayi hai, presentation Monday ko bhej dena."],
  ["hindi", "हिन्दी", "Hindi in Devanagari, with the right matras and full stops.", "क्या आप कल सुबह 10 बजे मिल पाएंगे?"],
];
function langs() {
  const box = h("div.hang", { role: "radiogroup", "aria-label": "Language" });
  const ex = h("div.example");
  const draw = () => {
    box.replaceChildren(...LANGS.map(([id, name], i) => h("button", {
      role: "radio", "aria-checked": String(S.settings.script === id), lang: id === "hindi" ? "hi" : "en", tabIndex: S.settings.script === id ? 0 : -1,
      onclick: () => pick(id),
      onkeydown: e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { pick(LANGS[(i + d + 4) % 4][0]); $("[aria-checked=true]", box).focus(); } },
    }, name)));
    const l = LANGS.find(l => l[0] === S.settings.script);
    ex.replaceChildren(l[2], h("q", {}, l[3]));
  };
  const pick = id => { S.settings.script = id; draw(); save({ script: id }); };
  draw();
  return [box, ex];
}
const time = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
const date = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });
function dayName(at) {
  const d = new Date(at), n = new Date(), days = Math.round((new Date(n.toDateString()) - new Date(d.toDateString())) / 864e5);
  return days === 0 ? "Today" : days === 1 ? "Yesterday" : date.format(d);
}
function historyList() {
  const H = S.history, out = [];
  out.push(h("div.heads", {}, h("h2", {}, "What you said"), H.items.length ? h("button.quiet", { onclick: clearAll }, "Clear all") : null));
  if (H.words && H.seconds > 5) {
    const wpm = Math.round(H.words / H.seconds * 60), saved = Math.round(H.words / 40 - H.seconds / 60);
    out.push(h("p", { style: "color:var(--soft)" }, `${H.words.toLocaleString()} words so far, at ${wpm} words a minute.` + (saved > 1 ? ` Typing them would have taken about ${saved} minutes longer.` : "")));
  }
  if (!H.items.length) out.push(h("p.empty", {}, S.settings.history ? "Your dictations will be listed here, so nothing you say gets lost." : "History is off. Turn it on in Settings to keep what you say."));
  let day;
  for (const i of H.items) {
    const d = dayName(i.at);
    if (d !== day) out.push(h("h3.day", {}, day = d));
    out.push(h("div.item", {}, h("time", {}, time.format(i.at)), h("div.said", {}, i.text), h("div.acts", {},
      h("button", { onclick: async () => { await call("copy_text", { text: i.text }); toast("Copied"); } }, "Copy"),
      h("button", { onclick: async () => { S.history = await call("forget", { id: i.id }); redrawHistory(); } }, "Delete"))));
  }
  return out;
}
let asked = 0;
async function clearAll(e) {
  if (Date.now() - asked > 4000) { asked = Date.now(); e.target.textContent = "Click again to delete everything"; setTimeout(() => e.target.textContent = "Clear all", 4000); return; }
  asked = 0; S.history = await call("forget", { id: null }); redrawHistory(); toast("History cleared");
}
function redrawHistory() { const b = $("#history"); if (b) b.replaceChildren(...historyList()); }
function home() {
  return h("section", {},
    h("h1", {}, "Hold ", ...keyCaps(), " and speak"),
    h("p.lead", {}, "Let go, and your words appear wherever you are typing. Tap twice to talk hands-free, and press Esc to cancel."),
    ...langs(),
    h("textarea", { id: "try", placeholder: `Try it here: click in this box, hold ${keyText()}, and say something.`, "aria-label": "Try it here", spellcheck: false }),
    h("div", { id: "history" }, ...historyList()));
}

// ---- Dictionary and snippets
function pairs(list, o) {
  const a = h(o.tall ? "textarea" : "input", { placeholder: o.toHint, rows: 3, spellcheck: false }), b = h("input", { placeholder: o.fromHint, spellcheck: false });
  const rows = h("div");
  const draw = () => rows.replaceChildren(...S.settings[list].map((e, i) => h("div.pair", {}, h("b", {}, o.tall ? e.from : e.to), h("span", {}, o.tall ? e.to : e.from ? `sounds like ${e.from}` : ""),
    h("button.quiet", { "aria-label": `Delete ${o.tall ? e.from : e.to}`, onclick: async () => { await save({ [list]: S.settings[list].filter((_, j) => j !== i) }); draw(); } }, "Delete"))),
    ...(S.settings[list].length ? [] : [h("p.empty", {}, o.empty)]));
  const add = async ev => {
    ev.preventDefault();
    const e = { from: b.value.trim(), to: a.value.trim() };
    if (!e.to) return a.focus();
    if (o.tall && !e.from) return b.focus();
    const same = o.tall ? "from" : "to";
    await save({ [list]: [e, ...S.settings[list].filter(x => x[same].toLowerCase() !== e[same].toLowerCase())] });
    a.value = b.value = ""; draw(); (o.tall ? b : a).focus();
  };
  draw();
  const fa = h("label.f", {}, o.toLabel, a), fb = h("label.f", {}, o.fromLabel, b);
  return h("section", {}, h("h1", {}, o.title), h("p.lead", {}, o.lead),
    h(o.tall ? "form.add.tall" : "form.add", { onsubmit: add }, ...(o.tall ? [fb, fa] : [fa, fb]), h("button.go", { type: "submit" }, o.add)), h("div", { style: "margin-top:26px" }, rows));
}
const words = () => pairs("words", {
  title: "Words Lafz should know", lead: "Names, brands and terms it gets wrong. It listens for them and spells them your way.",
  toLabel: "Write it as", toHint: "PayKaro", fromLabel: "Sounds like (optional)", fromHint: "pay karo, pe karo", add: "Add word", empty: "No words yet. Add your own name first.",
});
const snippets = () => pairs("snippets", {
  title: "Say a little, write a lot", lead: "Say the short phrase and Lafz writes the full text.", tall: true,
  fromLabel: "When I say", fromHint: "my address", toLabel: "Write", toHint: "12 MG Road, Pune 411001", add: "Add snippet", empty: "No snippets yet. An address, a signature or a UPI ID is a good first one.",
});

// ---- Tone
const TONES = [["formal", "Formal"], ["natural", "Natural"], ["casual", "Casual"], ["excited", "Excited"]];
const PLACES = [["email", "Email", "Gmail, Outlook"], ["work", "Work chat", "Slack, Teams, LinkedIn"], ["personal", "Personal messages", "WhatsApp, Telegram, Instagram"], ["other", "Everywhere else", "Documents, notes, browsers"]];
const SAMPLE = {
  formal: "Hello Priya, I am running late, I will join at 5:30 PM.", natural: "Hey Priya, I'm running late, I'll join at 5:30 PM.",
  casual: "Hey Priya, I'm running late, I'll join at 5:30 PM", excited: "Hey Priya, I'm running late, I'll join at 5:30 PM!",
};
function tone() {
  return h("section", {}, h("h1", {}, "The right tone in each place"), h("p.lead", {}, "Lafz sees which app you are in and writes to suit it."),
    ...PLACES.map(([id, name, apps]) => {
      const seg = h("div.seg", { role: "radiogroup", "aria-label": name }), q = h("q");
      const draw = () => {
        seg.replaceChildren(...TONES.map(([t, n]) => h("button", { role: "radio", "aria-checked": String(S.settings.tones[id] === t), onclick: async () => { await save({ tones: { ...S.settings.tones, [id]: t } }); draw(); } }, n)));
        q.textContent = SAMPLE[S.settings.tones[id]];
      };
      draw();
      return h("div.tone", {}, h("header", {}, h("div", {}, h("h2", {}, name), h("small", {}, apps)), seg), q);
    }));
}

// ---- Settings
const row = (name, note, control) => { const l = h("label.row", {}, h("span", {}, h("b", {}, name), note ? h("small", {}, note) : null), control); return l; };
const pick = (key, opts) => h("select", { onchange: e => save({ [key]: e.target.value }) }, ...opts.map(([v, n]) => h("option", { value: v, selected: S.settings[key] === v }, n)));
const flip = (on, f) => h("input", { type: "checkbox", role: "switch", checked: on, onchange: async e => { try { await f(e.target.checked); } catch { e.target.checked = !e.target.checked; } } });
function settings() {
  const s = S.settings;
  const key = h("input", { type: "password", placeholder: S.has_key ? "Saved. Paste a new one to replace it" : "sk-ant-…", autocomplete: "off", spellcheck: false, "aria-label": "Claude API key" });
  const keep = h("button.quiet", { onclick: async e => { e.preventDefault(); S.has_key = await call("set_key", { key: key.value }); key.value = ""; toast(S.has_key ? "Key saved" : "Key removed"); show("settings"); } }, "Save key");
  const test = h("button.quiet", { onclick: async e => { e.preventDefault(); e.target.textContent = "Testing…"; try { toast(await call("test_key")); } catch {} e.target.textContent = "Test"; } }, "Test");
  return h("section", {}, h("h1", {}, "Settings"),
    h("h2", {}, "Talking"),
    row("Talk key", "Hold to talk, tap twice for hands-free.", pick("hotkey", [["ctrl+win", "Ctrl + Win"], ["right-alt", "Right Alt"], ["right-ctrl", "Right Ctrl"], ["f8", "F8"]])),
    row("Microphone", null, pick("mic", [["", "Windows default"], ...S.mics.map(m => [m, m])])),
    row("Sounds", "A soft note when listening starts and when the text is in.", flip(s.sounds, v => save({ sounds: v }))),
    h("h2", {}, "Writing"),
    row("Put text in by", "Choose typing if an app does not accept a paste.", pick("insert", [["paste", "Pasting (fast)"], ["type", "Typing it out"]])),
    row("Space after each dictation", "So the next one carries on the same line.", flip(s.space, v => save({ space: v }))),
    row("Keep history", "The last 500 dictations, on this computer only. Sound is never saved.", flip(s.history, v => save({ history: v }))),
    row("Start with Windows", null, flip(S.autostart, async v => { await call("set_autostart", { on: v }); S.autostart = v; })),
    h("h2", {}, "Claude polish"),
    h("p", { style: "color:var(--soft)" }, "Lafz fixes grammar and punctuation on your computer, with no internet. For long or messy speech, Claude can give the text one more edit. That sends the text (never your voice) to Anthropic and is billed to your own API key."),
    row("Polish with Claude", S.has_key ? "Adds a second or more to each dictation of four words and up." : "Add an API key below first.", flip(s.polish, async v => { if (v && !S.has_key) { toast("Add your Claude API key first.", true); throw 0; } await save({ polish: v }); })),
    row("Model", null, pick("polish_model", [["claude-opus-5-6", "Opus 5.6, best writing"], ["claude-sonnet-5-6", "Sonnet 5.6, balanced"], ["claude-haiku-5-5", "Haiku 5.5, fastest, cheapest"]])),
    h("div.row", {}, h("span", {}, h("b", {}, "API key"), h("small", {}, "From platform.claude.com. Kept in Windows Credential Manager. Save an empty box to remove it.")), h("div.keyline", {}, key, S.has_key ? test : null, keep)),
    h("h2", {}, "About"),
    h("p", { style: "color:var(--soft)" }, `Lafz ${S.version}. Speech recognition by tinyasr. Free software under the GPL, version 3.`));
}

// ---- Frame
const PAGES = { home, words, snippets, tone, settings };
function show(p) {
  page = p;
  for (const b of document.querySelectorAll("nav button")) b.dataset.page === p ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current");
  $("#main").replaceChildren(PAGES[p]()); $("#main").scrollTop = 0;
}
const foot = () => $("#foot").textContent = S.ready ? "Your voice stays on this computer." : "Getting ready…";
async function start() {
  S = await call("state");
  show(page); foot();
  document.querySelectorAll("nav button").forEach(b => b.onclick = () => show(b.dataset.page));
  $("#min").onclick = () => win.minimize(); $("#max").onclick = () => win.toggleMaximize(); $("#close").onclick = () => win.hide();
  listen("ready", () => { S.ready = true; foot(); });
  listen("fatal", e => { $("#foot").textContent = e.payload; toast(e.payload, true); });
  listen("history", e => { S.history = e.payload; redrawHistory(); });
  listen("settings", e => { const l = S.settings.script !== e.payload.script; S.settings = e.payload; if (l && page === "home") { const t = $("#try").value; show("home"); $("#try").value = t; } });
  document.addEventListener("contextmenu", e => { if (!e.target.closest("textarea,input,.said")) e.preventDefault(); });
}
start();
