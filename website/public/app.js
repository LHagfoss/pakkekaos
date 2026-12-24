import { colors, cover, draw } from "./art.js";
import QR from "./qr.js";
const $ = (id) => document.getElementById(id);
const put = (id, value) => {
  const el = $(id);
  if (el.textContent !== String(value)) el.textContent = value;
};
const show = (id, on) => {
  $(id).hidden = !on;
};
const button = (label, click) => {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = label;
  b.onclick = click;
  return b;
};
const dialog = document.querySelector("dialog");
cover();
const decoder = new TextDecoder();
let wasm,
  levels,
  state,
  me,
  socket,
  session,
  token,
  lastPanel,
  lastSeen,
  attempt = 0,
  busy = false;
const ready = WebAssembly.instantiateStreaming(fetch("/game.wasm")).then(({ instance }) => {
  wasm = instance.exports;
  levels = read(wasm.init(0));
});
function read(len) {
  return JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.output_ptr(), len)));
}
const link = () => location.origin + "/?room=" + session.code;
function invite() {
  const code = new QR(0, 1);
  code.addData(link());
  code.make();
  const n = code.getModuleCount(),
    qr = $("qr");
  qr.width = qr.height = (n + 8) * 5;
  const c = qr.getContext("2d");
  c.fillStyle = "white";
  c.fillRect(0, 0, qr.width, qr.width);
  c.fillStyle = "#06152d";
  for (let j = 0; j < n; j++)
    for (let i = 0; i < n; i++) if (code.isDark(j, i)) c.fillRect((i + 4) * 5, (j + 4) * 5, 5, 5);
  put("pin", session.code);
  put("share", session.code);
  put("copy", "Kopier lenke");
}
$("share").onclick = $("copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText(link());
    put("copy", "Kopiert!");
  } catch {
    prompt("Lenke til spillet", link());
  }
};
$("name").value = localStorage.getItem("nisse") || "";
$("code").value = new URLSearchParams(location.search).get("room") || "";
async function discover() {
  if (busy || session || document.hidden) return;
  try {
    const list = await (await fetch("/near", { cache: "no-store" })).json();
    if (session) return;
    $("near").replaceChildren(
      ...list.map((code) =>
        button("Bli med på Wi-Fi · " + code, () => {
          $("code").value = code;
          enter(false);
        }),
      ),
    );
    if (!list.length) put("near", "Ingen spill funnet på Wi-Fi ennå");
  } catch {
    put("near", "Bruk koden fra verten");
  }
}
discover();
setInterval(discover, 4500);
function status(message) {
  show("status", !!message);
  put("status", message);
}
function send(...args) {
  if (socket?.readyState === 1) socket.send(JSON.stringify(args));
}
function home(message = "") {
  const old = socket;
  socket = null;
  old?.close();
  if (session) sessionStorage.removeItem("seat:" + session.code);
  session = state = me = null;
  attempt = 0;
  busy = false;
  lastPanel = null;
  wake?.release();
  dialog.close();
  show("play", false);
  show("room", false);
  show("home", true);
  show("sky", true);
  status("");
  put("error", message);
  history.replaceState(null, "", "/");
  discover();
}
async function enter(create, screen = false) {
  if (busy || session) return;
  const name = $("name").value.trim(),
    code = $("code").value.trim().toUpperCase();
  if (!screen && !name) {
    $("name").focus();
    return put("error", "Skriv et navn.");
  }
  if (!create && !/^[A-Z2-9]{6}$/.test(code)) {
    $("code").focus();
    return put("error", "Skriv romkoden på seks tegn.");
  }
  if (!screen) localStorage.setItem("nisse", name);
  busy = true;
  put("error", "Kobler til …");
  token = crypto.randomUUID();
  try {
    await ready;
    connect(create ? "" : code, name, screen);
  } catch {
    home("Kunne ikke laste spillet. Last siden på nytt.");
  }
}
function connect(code, name, screen) {
  const ws = (socket = new WebSocket(
    location.origin.replace(/^http/, "ws") + "/play" + (code ? "?room=" + code : ""),
  ));
  ws.binaryType = "arraybuffer";
  const timeout = setTimeout(() => {
    if (socket === ws && ws.readyState !== 1) ws.close();
  }, 8000);
  ws.onopen = () => {
    lastSeen = Date.now();
    ws.send(JSON.stringify([name, token, screen]));
  };
  ws.onmessage = ({ data }) => {
    if (socket !== ws) return;
    lastSeen = Date.now();
    if (data === "pong") return;
    if (typeof data === "string") {
      session = JSON.parse(data);
      sessionStorage.setItem("seat:" + session.code, JSON.stringify({ token, name, screen }));
      keepAwake();
      attempt = 0;
      busy = false;
      status("");
      lastPanel = null;
      history.replaceState(null, "", link());
      invite();
      show("home", false);
      put("error", "");
      return;
    }
    if (!session || data.byteLength > 65536) return;
    const ptr = wasm.input_ptr();
    new Uint8Array(wasm.memory.buffer, ptr, data.byteLength).set(new Uint8Array(data));
    const len = wasm.decode(data.byteLength);
    if (!len) return home("Kunne ikke lese spillet. Last siden på nytt.");
    update(read(len).State);
  };
  ws.onclose = (e) => {
    clearTimeout(timeout);
    if (socket !== ws) return;
    if (session && (e.code !== 4000 || e.reason === "Tilkoblingen ble brutt") && attempt++ < 5) {
      status("Kobler til igjen …");
      setTimeout(() => {
        if (socket === ws) connect(session.code, name, screen);
      }, 500 * attempt);
    } else home(e.reason || "Mistet forbindelsen. Prøv igjen.");
  };
}
setInterval(() => {
  if (socket?.readyState === 1) {
    if (Date.now() - lastSeen > 12000) socket.close();
    else send("ping");
  }
}, 4000);
$("entry").onsubmit = (e) => {
  e.preventDefault();
  enter(false);
};
$("create").onclick = () => enter(true);
$("screen").onclick = () => enter(true, true);
$("leave").onclick =
  $("exit").onclick =
  $("help").onclick =
    () => {
      release();
      show("quit", session);
      dialog.showModal();
    };
$("quit").onclick = () => {
  send("quit");
  home();
};
$("back").onclick = () => dialog.close();
$("start").onclick = () => send("start");
$("bot").onclick = () => send("bot");

const upgrades = {
  Shoes: ["Joggesko", "Løp fortere"],
  Sack: ["Større sekk", "Bær fem pakker"],
  Dash: ["Sprettbein", "Stup dobbelt så ofte"],
  Spikes: ["Brodder", "Tål is og snøstorm"],
  Magnet: ["Magnet", "Plukk opp fra lengre hold"],
  Helmet: ["Hjelm", "Behold halvparten når du faller"],
  Thief: ["Tyvfingre", "Stjel en pakke når du treffer noen"],
};
const events = {
  Ice: "Glatt is!",
  Dark: "Strømbrudd!",
  Rain: "Pakkeregn!",
  Grinch: "Grinchen jakter på lederen!",
  Storm: "Snøstorm!",
  Glogg: "Gløgg! Omvendt styring",
  Double: "Doble poeng!",
  Runaway: "Sleden stikker!",
  Deer: "Se opp for reinsdyr!",
  Bombs: "Julebomber!",
  Potato: "Bombesisten! Gi den videre",
  Snowballs: "Snøballkrig!",
};
const powers = {
  Rocket: "Rakett",
  Star: "Stjerne",
  Snow: "Snøballer",
  Giant: "Kjempe",
  Magnet: "Magnet",
  Swap: "Plassbytte",
  Freeze: "Frys",
  Rob: "Pakketyv",
  Thunder: "Lyn",
};
function panel(g) {
  const lobby = g.phase === "Lobby",
    end = g.phase === "Podium",
    last = g.round >= g.rules.rounds;
  put(
    "title",
    lobby ? "Venterom" : end ? "Pallen" : "Pause" + (g.left ? " · " + Math.ceil(g.left) + " s" : ""),
  );
  const key = JSON.stringify([session.host, g.phase, g.round, g.players, g.rules]);
  if (lastPanel === key) return;
  lastPanel = key;
  const host = session.host;
  show("invite", lobby);
  show("admin", host);
  show("wait", !host);
  show("bot", lobby);
  show("config", !end);
  $("start").disabled = lobby && !g.players.length;
  put("start", lobby ? "Start spillet" : end ? "Til venterommet" : last ? "Vis pallen" : "Neste runde");
  const ranked = [...g.players].sort((a, b) => b.score - a.score);
  put(
    "result",
    lobby
      ? g.players.length + " / 12 spillere"
      : end
        ? ranked[0].name + " vant!"
        : "Runde " + g.round + " av " + g.rules.rounds,
  );
  $("roster").classList.toggle("ranked", !lobby);
  $("roster").replaceChildren(
    ...ranked.map((p, i) => {
      const row = document.createElement("div"),
        name = document.createElement("b");
      row.className = "player";
      name.style.color = colors[p.id];
      name.textContent = p.name + (p === me ? " (du)" : "") + (p.online ? "" : " · ute");
      row.append(
        lobby ? "" : i + 1 + ".",
        name,
        lobby ? "" : (end ? "" : "+" + p.tally.points + "  ·  ") + p.score + " p",
      );
      return row;
    }),
  );
  $("choices").replaceChildren();
  if (!lobby && !end && me?.offer.length) {
    $("choices").append(
      "Velg en oppgradering",
      ...me.offer.map((u, i) => {
        const [name, what] = upgrades[u],
          b = button(name, () => send("pick", i)),
          small = document.createElement("small");
        small.textContent = what;
        b.append(small);
        return b;
      }),
    );
  }
  const awards = [];
  if (!lobby) {
    for (const [key, title] of [
      ["parcels", "Postnissen"],
      ["bumps", "Bøllenissen"],
      ["bumped", "Pechnissen"],
    ]) {
      const value = (p) => (end ? p.total : p.tally)[key];
      const best = [...ranked].sort((a, b) => value(b) - value(a))[0];
      if (value(best)) awards.push(title + ": " + best.name + " (" + value(best) + ")");
    }
  }
  put("awards", awards.join(" · "));
  const r = g.rules;
  const settings = [
    ["Runder", r.rounds],
    ["Rundelengde", r.secs + " s"],
    ["Kaos", ["Rolig", "Vanlig", "Mye", "Fullt"][r.kaos]],
    ["Pause", r.pause ? r.pause + " s" : "Manuell"],
    ["Oppgraderinger", r.upgrades ? "På" : "Av"],
  ];
  $("settings").replaceChildren(
    ...settings.map(([label, value], i) => {
      const row = document.createElement("div"),
        name = document.createElement("span"),
        v = document.createElement("b");
      name.textContent = label;
      v.textContent = value;
      row.className = "setting";
      row.append(
        name,
        button("−", () => send("adjust", i, false)),
        v,
        button("+", () => send("adjust", i, true)),
      );
      return row;
    }),
  );
}
function update(g) {
  const playing = ["Countdown", "Play"].includes(g.phase);
  if (g.phase !== state?.phase || !lastPanel) {
    show("room", !playing);
    show("play", playing);
    show("sky", !playing);
    show("controls", session.id !== null);
    if (!playing) {
      release();
      $("config").open = false;
    }
    if (g.phase !== state?.phase) window.scrollTo(0, 0);
  }
  state = g;
  me = g.players.find((p) => p.id === session.id);
  if (!playing) return panel(g);
  lastPanel = "play";
  const t = Math.ceil(g.left),
    start = g.phase === "Countdown";
  put(
    "time",
    g.round +
      "/" +
      g.rules.rounds +
      " · " +
      (start ? "Klar" : Math.floor(t / 60) + ":" + String(t % 60).padStart(2, "0")),
  );
  const top = [...g.players].sort((a, b) => b.score - a.score);
  put(
    "score",
    me
      ? me.score + " p"
      : top
          .slice(0, 3)
          .map((p) => p.name + " " + p.score)
          .join(" · "),
  );
  put(
    "bag",
    me
      ? "Sekk " + me.carry.length + "/" + (me.power === "Magnet" ? 8 : me.upgrades.includes("Sack") ? 5 : 3)
      : session.code,
  );
  put("countdown", start ? levels[g.level].name + "\n" + t : "");
  const stop = g.events.find(([e]) => e === "Stop");
  const action = stop
    ? stop[1] <= 3.5
      ? "STÅ STILLE!"
      : "Stopp om " + Math.ceil(stop[1] - 3.5) + " …"
    : g.events.map(([e]) => events[e]).join(" · ");
  const power = me?.frozen
    ? "Frosset!"
    : me?.power
      ? powers[me.power] + " · " + Math.ceil(me.power_left) + " s"
      : "";
  put("notice", start ? "Ta pakker og løp til sleden" : [action, power || g.news].filter(Boolean).join("\n"));
  put("dash", me?.power === "Snow" ? "KAST" : "STUP");
}
function render(t) {
  if (state && !$("play").hidden) draw($("field"), state, levels[state.level], me, t / 1000);
  requestAnimationFrame(render);
}
requestAnimationFrame(render);
let finger,
  origin,
  previous = "";
const keys = new Set(),
  stick = $("stick"),
  play = $("play");
function turn(x, y) {
  const value = x + "," + y;
  if (value !== previous) send("turn", x, y);
  previous = value;
  stick.firstElementChild.style.transform = "translate(" + x * 28 + "px," + y * 28 + "px)";
}
function release() {
  keys.clear();
  finger = null;
  stick.style.left = stick.style.top = "";
  turn(0, 0);
}
function move(e) {
  if (finger !== e.pointerId) return;
  const x = e.clientX - origin[0],
    y = e.clientY - origin[1],
    r = Math.hypot(x, y);
  turn(
    Math.abs(x) > Math.max(7, r * 0.38) ? Math.sign(x) : 0,
    Math.abs(y) > Math.max(7, r * 0.38) ? Math.sign(y) : 0,
  );
}
play.onpointerdown = (e) => {
  if (!me || e.target === $("exit")) return;
  e.preventDefault();
  if (e.target === $("dash") || e.clientX > innerWidth * 0.62) {
    send("dash");
    return;
  }
  if (finger != null) return;
  finger = e.pointerId;
  play.setPointerCapture(finger);
  const rect = stick.getBoundingClientRect();
  origin = [rect.x + rect.width / 2, rect.y + rect.height / 2];
  if (Math.hypot(e.clientX - origin[0], e.clientY - origin[1]) > 65) {
    origin = [e.clientX, e.clientY];
    stick.style.left = origin[0] - 58 + "px";
    stick.style.top = origin[1] - 58 + "px";
  }
  move(e);
};
play.onpointermove = move;
play.onpointerup =
  play.onpointercancel =
  play.onlostpointercapture =
    (e) => {
      if (finger === e.pointerId) release();
    };
play.oncontextmenu = (e) => e.preventDefault();
addEventListener("blur", release);
document.addEventListener("visibilitychange", () => {
  if (document.hidden) release();
});
function keyboard(e) {
  if (!session || dialog.open) return;
  const k = e.key.toLowerCase(),
    down = e.type === "keydown";
  if ($("play").hidden) {
    if (down && me?.offer.length && "123".includes(k)) send("pick", Number(k) - 1);
    return;
  }
  if (k === " ") {
    e.preventDefault();
    if (down && !e.repeat) send("dash");
    return;
  }
  if (!["arrowleft", "arrowright", "arrowup", "arrowdown", "w", "a", "s", "d"].includes(k)) return;
  e.preventDefault();
  if (down) keys.add(k);
  else keys.delete(k);
  const has = (a, b) => Number(keys.has(a) || keys.has(b));
  turn(has("d", "arrowright") - has("a", "arrowleft"), has("s", "arrowdown") - has("w", "arrowup"));
}
addEventListener("keydown", keyboard);
addEventListener("keyup", keyboard);

let wake;
async function keepAwake() {
  if (document.hidden || !session || !navigator.wakeLock || (wake && !wake.released)) return;
  try {
    wake = await navigator.wakeLock.request("screen");
  } catch {}
}
document.addEventListener("visibilitychange", keepAwake);
const existing = $("code").value;
const seat = sessionStorage.getItem("seat:" + existing);
if (seat) {
  const saved = JSON.parse(seat);
  token = saved.token;
  busy = true;
  put("error", "Kobler til igjen …");
  ready.then(() => connect(existing, saved.name, saved.screen)).catch(() => home("Last siden på nytt."));
}
