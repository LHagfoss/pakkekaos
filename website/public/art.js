export const colors = [
  "#ff5555",
  "#50c8ff",
  "#ffd746",
  "#6ee16e",
  "#ff82dc",
  "#ff9b3c",
  "#af87ff",
  "#3ce1c8",
  "#c8f050",
  "#ffb4aa",
  "#7896ff",
  "#dcdcdc",
];
const white = "#fff9e9",
  gold = "#ffda59",
  ink = "#091934";
const paint = {
  W: white,
  Y: gold,
  R: "#fa4251",
  O: "#bb2843",
  G: "#21a079",
  D: "#0e685f",
  B: "#a5694c",
  K: ink,
  S: "#ffce97",
  T: "#ea785e",
  V: "#a35ef3",
  I: "#93defd",
};
const sprites = {
  elf: [
    "...WW..",
    "...PP..",
    "..PPP..",
    ".PPPPP.",
    "WWWWWWW",
    ".SKSKS.",
    ".SSTSS.",
    ".WWWWW.",
    "PPWWWPP",
    "PPPWPPP",
    ".KK.KK.",
  ],
  gift: [".YY.YY.", "..YYY..", "RRRYRRR", "RORYROR", "YYYYYYY", "RRRYRRR", "OOOYOOO"],
  tree: [
    "....Y....",
    "...WWW...",
    "...GGG...",
    "..GGRGG..",
    "..DDGGD..",
    ".WWGGGWW.",
    ".GYGGGYG.",
    "GGGGRGGGG",
    "DDDDDDDDD",
    "...BBB...",
  ],
  pipe: ["WWWWWWW", "RKKKKKR", "RKKKKKR", "ORRRORR", "RRORRRR", "ORRRORR"],
  box: ["VVVVVVV", "VVWWWVV", "VVVVWVV", "VVVWWVV", "VVVVVVV", "VVVWVVV", "VVVVVVV"],
  bomb: ["...Y", "..W.", ".KK.", "KKKK", ".KK."],
  deer: ["B..B......", ".BB.......", "BBBB......", "RBBBBBBBB.", "..BBBBBBBW", "..B.B.B.B.", "..B.B.B.B."],
  thief: ["..RRW", ".RRR.", ".GGG.", "GKGKG", "GGGGG", ".RRR.", ".G.G."],
  sled: [
    "..............R..",
    ".YG.RR.GG......R.",
    ".GYGRRYGGY....RR.",
    "RRRRRRRRRRRRRRRR.",
    "RWWWWWWWWWWWWWRR.",
    "ORRRRRRRRRRRRRO..",
    "..Y....Y....Y....",
    "YYYYYYYYYYYYYYYYY",
    ".YYYYYYYYYYYYYYY.",
  ],
};
const cache = new Map();
function sprite(c, key, x, y, s, p = "", flip = false) {
  const id = key + p;
  if (!cache.has(id)) {
    const rows = sprites[key],
      tile = document.createElement("canvas");
    tile.width = rows[0].length;
    tile.height = rows.length;
    const ctx = tile.getContext("2d");
    rows.forEach((row, j) =>
      [...row].forEach((v, i) => {
        if (v === ".") return;
        ctx.fillStyle = v === "P" ? p : key === "gift" && p ? (v === "Y" ? white : gold) : paint[v];
        ctx.fillRect(i, j, 1, 1);
      }),
    );
    cache.set(id, tile);
  }
  const t = cache.get(id);
  c.save();
  c.translate(x, y);
  if (flip) c.scale(-1, 1);
  c.drawImage(t, (-t.width * s) / 2, (-t.height * s) / 2, t.width * s, t.height * s);
  c.restore();
}
function box(c, x, y, w, h, color) {
  c.fillStyle = color;
  c.fillRect(x, y, w, h);
}
function oval(c, x, y, w, h, color) {
  c.fillStyle = color;
  c.beginPath();
  c.ellipse(x, y, w, h, 0, 0, Math.PI * 2);
  c.fill();
}
function text(c, x, y, word, color = white, size = 2) {
  c.font = "900 " + size + "px system-ui";
  c.textAlign = "center";
  c.fillStyle = color;
  c.strokeStyle = ink;
  c.lineWidth = size * 0.27;
  c.lineJoin = "round";
  c.strokeText(word, x, y);
  c.fillText(word, x, y);
}
export function cover() {
  const logo = document.querySelector("#logo"),
    c = logo.getContext("2d");
  c.imageSmoothingEnabled = false;
  const letters = {
    P: [30, 19, 19, 30, 16, 16, 16],
    A: [14, 27, 17, 31, 17, 17, 17],
    K: [17, 19, 22, 28, 22, 19, 17],
    E: [31, 16, 16, 30, 16, 16, 31],
    O: [14, 27, 17, 17, 17, 27, 14],
    S: [15, 16, 16, 14, 1, 1, 30],
  };
  function title(word, y, color, side) {
    for (const [dy, fill] of [
      [4, ink],
      [2, side],
      [0, color],
    ])
      [...word].forEach((a, i) =>
        letters[a].forEach((row, j) => {
          for (let b = 0; b < 5; b++)
            if (row & (16 >> b))
              box(c, 90 - (word.length * 6 - 1) * 2 + (i * 6 + b) * 4, y + dy + j * 4, 4, 4, fill);
        }),
      );
  }
  title("PAKKE", 6, white, "#87b8df");
  title("KAOS", 40, "#ff5355", "#ac2444");
  sprite(c, "elf", 23.5, 50.5, 5, "#f64350");
  sprite(c, "gift", 155, 59, 4);
  for (const [x, y] of [
    [13, 16],
    [154, 28],
    [167, 8],
    [36, 79],
    [142, 81],
  ]) {
    box(c, x - 3, y, 7, 1, gold);
    box(c, x, y - 3, 1, 7, gold);
  }
  const sky = document.querySelector("#sky");
  function background() {
    const w = (sky.width = Math.ceil(innerWidth / 3)),
      h = (sky.height = Math.ceil(innerHeight / 3)),
      b = sky.getContext("2d");
    let grad = b.createLinearGradient(0, 0, 0, h);
    ["#06102a", "#133262", "#32749a", "#132749"].forEach((v, i) => grad.addColorStop(i / 3, v));
    box(b, 0, 0, w, h, grad);
    for (let i = 0; i < (w * h) / 140; i++)
      box(
        b,
        Math.floor(Math.random() * w),
        Math.floor(Math.random() * h),
        1,
        1,
        i % 4 ? "#ddfaff66" : "#ffffed",
      );
    for (let layer = 0; layer < 3; layer++) {
      const base = h * (0.52 + layer * 0.17);
      for (let x = 0; x < w; x++) {
        const y = Math.floor(base + Math.sin(x / 22 + layer * 4) * 8 + Math.cos(x / 7) * 3);
        box(b, x, y, 1, h, ["#183c61", "#102947", "#081a32"][layer]);
        if (x % 9 === 0) {
          const tall = Math.floor(8 + Math.random() * 14 + layer * 7);
          for (let j = 0; j < tall; j++) {
            const r = Math.floor(j * 0.24 + (j % 6) * 0.5);
            box(b, x - r, y - tall + j, 2 * r + 1, 1, ["#183c61", "#102947", "#081a32"][layer]);
          }
        }
      }
    }
    for (let i = 0; i < (w * h) / 280; i++)
      box(
        b,
        Math.floor(Math.random() * w),
        Math.floor(Math.random() * h),
        i % 7 ? 1 : 2,
        i % 7 ? 1 : 2,
        "#e8f6ff66",
      );
  }
  background();
  addEventListener("resize", background);
}
let terrain, level;
function ground(l) {
  level = l;
  terrain = document.createElement("canvas");
  terrain.width = 1560;
  terrain.height = 840;
  const c = terrain.getContext("2d");
  c.scale(10, 10);
  c.imageSmoothingEnabled = false;
  const base = "rgb(" + l.ground + ")";
  box(c, 0, 0, 156, 84, base);
  for (let j = 0; j < 84; j += 7)
    for (let i = 0; i < 156; i += 7) if ((i + j) % 2) box(c, i, j, 7, 7, "#8ccfff0c");
  for (let i = 0; i < 800; i++) box(c, Math.random() * 156, Math.random() * 84, 0.4, 0.25, "#94e8ff33");
  for (const [x, y, w, h] of l.ponds) {
    oval(c, x, y, w, h, "#70b8da");
    oval(c, x, y, w - 0.4, h - 0.4, "#2c5e84");
    for (let i = 0; i < 15; i++)
      box(c, x - w * 0.62 + Math.random() * w, y - h * 0.56 + Math.random() * h, 2, 0.24, "#81c5dc77");
  }
  if (l.island) oval(c, 78, 42, 20, 11, base);
  for (const [x, y] of l.holes) {
    oval(c, x, y, 4.7, 3.8, "#79cede");
    oval(c, x, y, 4.5, 3.5, "#030d1f");
  }
  for (const { x, y, w, h, look } of l.walls) {
    const color = { Rock: "#697b95", Candy: "#e34859", House: "#a74e49", Crate: "#bb7c50" }[look];
    box(c, x, y + 0.6, w, h, "#061327");
    box(c, x, y, w, h, color);
    box(c, x, y, w, 1, white);
    if (look === "Candy") for (let i = 0; i < w; i += 3) box(c, x + i, y, 1, h, white);
    if (look === "House") for (let i = 1; i < w - 2; i += 4) box(c, x + i, y + 2, 2, 2, gold);
    if (look === "Crate") {
      c.strokeStyle = "#65383c";
      c.lineWidth = 0.55;
      c.strokeRect(x + 0.6, y + 0.6, w - 1.2, h - 1.2);
    }
  }
  for (const { x, y, w, h, v } of l.belts) {
    box(c, x, y, w, h, "#4b607e");
    for (let i = x + 2; i < x + w; i += 4)
      for (let j = y + 2; j < y + h; j += 4)
        text(c, i, j + 1, v[0] ? (v[0] > 0 ? "›" : "‹") : v[1] > 0 ? "↓" : "↑", white, 3);
  }
  for (const [x, y] of l.trees) {
    oval(c, x, y + 3, 4, 1.5, "#07162b");
    sprite(c, "tree", x, y, 0.87);
  }
  for (const [x, y] of l.chimneys) sprite(c, "pipe", x, y, 0.95);
}
const clamp = (n, a, b) => Math.max(a, Math.min(b, n));
export function draw(canvas, g, l, me, t) {
  if (l !== level) ground(l);
  const w = innerWidth,
    h = innerHeight,
    d = Math.min(2, devicePixelRatio);
  if (canvas.width !== Math.round(w * d) || canvas.height !== Math.round(h * d)) {
    canvas.width = Math.round(w * d);
    canvas.height = Math.round(h * d);
  }
  const c = canvas.getContext("2d");
  c.setTransform(d, 0, 0, d, 0, 0);
  c.imageSmoothingEnabled = false;
  box(c, 0, 0, w, h, "#08162b");
  const z = me
    ? Math.max(Math.min(w / 64, h / 47), Math.min(w / 156, h / 84))
    : Math.min(w / 158, (h - 82) / 86);
  const hw = w / z / 2,
    hh = h / z / 2;
  const cx = me && hw < 78 ? clamp(me.x, hw - 5, 161 - hw) : 78,
    cy = me && hh < 42 ? clamp(me.y, hh - 10, 94 - hh) : 42;
  const offset = me ? 0 : 38;
  c.translate(w / 2, h / 2 + offset);
  c.scale(z, z);
  c.translate(-cx, -cy);
  box(c, -0.6, -0.6, 157.2, 85.2, "#659eb8");
  c.drawImage(terrain, 0, 0, 156, 84);
  const has = (name) => g.events.some((a) => a[0] === name);
  if (has("Ice")) box(c, 0, 0, 156, 84, "#75cef52b");
  const [sx, sy] = g.sleigh;
  oval(c, sx, sy, 9, 5.5, "#ffd4462b");
  sprite(c, "sled", sx, sy, 0.96);
  for (const { x, y, value } of g.items) {
    if (value > 1) oval(c, x, y, 4, 4, "#ffdb443d");
    sprite(c, "gift", x, y, value > 1 ? 0.78 : 0.59, value > 1 ? "gold" : "");
  }
  for (const [x, y] of g.boxes) sprite(c, "box", x, y + Math.sin(t * 5) * 0.35, 0.84);
  for (const [x, y, left] of g.bombs) {
    oval(c, x, y, 7, 6, "#ff33332e");
    sprite(c, "bomb", x, y, 1);
    text(c, x, y - 3, Math.ceil(left), gold);
  }
  for (const [x, y] of g.booms) oval(c, x, y, 9, 7, "#ff752fc4");
  for (const [x, y] of g.icicles) {
    oval(c, x, y, 4, 3, "#ff556680");
    text(c, x, y + 1, "!", white, 4);
  }
  for (const [x, y] of g.shards) text(c, x, y, "✦", "#98eeff", 5);
  for (const [x, y] of g.bolts) text(c, x, y, "ϟ", gold, 9);
  for (const [x, y] of g.deer) sprite(c, "deer", x, y, 0.9, "", g.wind > 0);
  if (g.grinch) sprite(c, "thief", ...g.grinch, 1.1);
  for (const b of g.snowballs) oval(c, b.x, b.y, 1.1, 1.1, white);
  for (const b of g.rollers) {
    oval(c, b.x, b.y, 5, 5, "#95bee9");
    oval(c, b.x, b.y - 0.7, 4.3, 4.3, white);
  }
  for (const p of g.players.filter((p) => p.online).sort((a, b) => Number(a === me) - Number(b === me))) {
    const { x, y, id } = p,
      s = p.power === "Giant" ? 1.15 : 0.68,
      col = colors[id % 12];
    if (p === me) oval(c, x, y + 3.1, 3.9, 1.65, white);
    oval(c, x, y + 3.1, 3.4, 1.2, ink);
    if (p.dash) oval(c, x - p.vx * 0.05, y - p.vy * 0.05, 4, 3, col + "99");
    if (p.power) oval(c, x, y, 4.5, 4.5, p.power === "Star" ? "#ffda5988" : "#ca73ff55");
    sprite(c, "elf", x, y + (Math.hypot(p.vx, p.vy) > 3 ? 0.3 * Math.sin(t * 24) : 0), s, col);
    if (p.frozen > 0) box(c, x - 3, y - 4, 6, 8, "#7cf1ffbb");
    const bomb = g.potato?.[0] === id;
    const label = bomb
      ? "BOMBE " + Math.ceil(g.potato[1])
      : p.stun
        ? "***"
        : p.cheer
          ? "+" + p.cheered
          : (g.king === id ? "♛ " : "") + p.name + (p.carry.length ? " · " + p.carry.length : "");
    text(c, x, y - 6 * s - 1, label, bomb || p.cheer ? gold : p === me ? white : col, Math.max(1.95, 11 / z));
  }
  if (has("Dark")) {
    let shade = "#02051888";
    if (me) {
      shade = c.createRadialGradient(me.x, me.y, 10, me.x, me.y, 14);
      shade.addColorStop(0, "#02051800");
      shade.addColorStop(1, "#020518");
    }
    box(c, 0, 0, 156, 84, shade);
  }
  if (!l.indoor || has("Storm"))
    for (let i = 0; i < 130; i++) {
      const x = (((i * 17.41 + t * (has("Storm") ? g.wind * 42 : 1)) % 156) + 156) % 156;
      box(c, x, (i * 15.3 + t * (3 + (i % 4))) % 84, 0.32, 0.32, "#ffffff99");
    }
  if (me && me.carry.length && !has("Dark") && (Math.abs(sx - cx) > hw - 7 || Math.abs(sy - cy) > hh - 10)) {
    const dx = sx - cx,
      dy = sy - cy,
      f = Math.min((hw - 5) / Math.abs(dx), (hh - 11) / Math.abs(dy));
    c.translate(cx + dx * f, cy + dy * f);
    c.rotate(Math.atan2(dy, dx));
    text(c, 0, 1.4, "➜", gold, 5);
  }
}
