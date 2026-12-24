import { DurableObject } from "cloudflare:workers";
import game from "./public/game.wasm";

function network(ip) {
  if (!ip.includes(":")) return ip;
  const [before, after = ""] = ip.split("::");
  const left = before ? before.split(":") : [];
  const right = after ? after.split(":") : [];
  return [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill("0"), ...right]
    .slice(0, 4)
    .join(":");
}

const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const randomCode = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(6)), (b) => alphabet[b % 32]).join("");

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const key = "near-" + network(request.headers.get("CF-Connecting-IP") || "local");
    if (url.pathname === "/near") {
      const list = await env.ROOMS.getByName(key).nearby();
      return Response.json(list, { headers: { "Cache-Control": "no-store" } });
    }
    if (url.pathname !== "/play") return new Response("Ukjent adresse", { status: 404 });
    if (request.headers.get("Upgrade") !== "websocket" || request.headers.get("Origin") !== url.origin)
      return new Response("WebSocket kreves", { status: 403 });
    const code = url.searchParams.get("room");
    if (code !== null && !/^[A-Z2-9]{6}$/.test(code)) return new Response("Feil kode", { status: 400 });
    const room = code || randomCode();
    const headers = new Headers(request.headers);
    headers.set("X-Network", key);
    headers.set("X-Room", room);
    return env.ROOMS.getByName("game-" + room).fetch(request.url, { headers });
  },
};

function end(socket, reason) {
  try {
    socket.close(4000, reason);
  } catch {}
}

export class Room extends DurableObject {
  listings = new Map();
  clients = new Set();
  nearby() {
    for (const [code, entry] of this.listings) if (entry.until < Date.now()) this.listings.delete(code);
    return Array.from(this.listings.keys());
  }
  announce(code, active) {
    this.nearby();
    if (!active) this.listings.delete(code);
    else if (this.listings.size < 12) this.listings.set(code, { until: Date.now() + 20000 });
  }
  fetch(request) {
    const [client, ws] = Object.values(new WebSocketPair());
    ws.accept();
    const create = !new URL(request.url).searchParams.has("room");
    const member = { ws, last: Date.now(), since: Date.now(), count: 0 };
    const timeout = setTimeout(() => end(ws, "Prøv igjen"), 6000);
    ws.addEventListener("message", ({ data }) => {
      if (Date.now() - member.since >= 1000) {
        member.since = Date.now();
        member.count = 0;
      }
      if (typeof data !== "string" || data.length > 256 || ++member.count > 90)
        return end(ws, "Ugyldig melding");
      let args;
      try {
        args = JSON.parse(data);
      } catch {
        return end(ws, "Ugyldig melding");
      }
      if (!Array.isArray(args)) return end(ws, "Ugyldig melding");
      member.last = Date.now();
      if (!this.clients.has(member)) {
        clearTimeout(timeout);
        this.join(member, args, create, request.headers);
      } else this.action(member, args);
    });
    const close = () => {
      clearTimeout(timeout);
      this.remove(member);
    };
    ws.addEventListener("close", close);
    ws.addEventListener("error", close);
    return new Response(null, { status: 101, webSocket: client });
  }
  join(m, [name, token, screen], create, headers) {
    if (typeof name !== "string" || typeof token !== "string" || !/^[a-f0-9-]{36}$/.test(token))
      return end(m.ws, "Ugyldig navn");
    if (create) {
      if (this.engine) return end(m.ws, "Prøv igjen");
      this.engine = new WebAssembly.Instance(game).exports;
      this.engine.init(crypto.getRandomValues(new Uint32Array(1))[0]);
      this.host = token;
      this.screen = !!screen;
      this.code = headers.get("X-Room");
      this.directory = headers.get("X-Network");
    }
    if (!this.engine) return end(m.ws, "Fant ikke rommet. Sjekk koden.");
    m.token = token;
    m.host = token === this.host;
    const e = this.engine;
    const previous = [...this.clients].find((c) => c.token === token);
    if (previous) {
      this.clients.delete(previous);
      end(previous.ws, "Åpnet i en annen fane");
      m.id = previous.id;
      if (m.id !== null) e.turn(m.id, 0, 0);
    } else if (m.host && this.screen) m.id = null;
    else {
      const bytes = new TextEncoder().encode(name);
      const ptr = e.input_ptr();
      new Uint8Array(e.memory.buffer, ptr, bytes.length).set(bytes);
      m.id = e.join(bytes.length);
      if (m.id < 0) {
        const error = new TextDecoder().decode(new Uint8Array(e.memory.buffer, e.output_ptr(), -m.id));
        if (create) this.engine = null;
        return end(m.ws, error);
      }
    }
    this.clients.add(m);
    if (!create && this.clients.size === 1) this.advertise(true);
    m.ws.send(JSON.stringify({ id: m.id, host: m.host, code: this.code }));
    if (create) {
      this.active = false;
      this.last = Date.now();
      this.advertise(true);
      this.timer = setInterval(() => this.run(), 33);
    }
    this.dirty = true;
  }
  advertise(open) {
    this.adTime = Date.now();
    this.ctx.waitUntil(
      this.env.ROOMS.getByName(this.directory)
        .announce(this.code, open)
        .catch(() => {}),
    );
  }
  action(m, [cmd, a, b]) {
    const e = this.engine;
    if (cmd === "quit") {
      this.remove(m);
      return end(m.ws, "Forlot rommet");
    }
    if (cmd === "ping") return m.ws.send("pong");
    if (m.host) {
      if (cmd === "start") e.start();
      if (cmd === "bot") e.bot();
      if (cmd === "adjust" && Number.isInteger(a) && a >= 0 && a <= 4) e.adjust(a, b === true);
    }
    if (m.id !== null) {
      if (cmd === "turn" && [-1, 0, 1].includes(a) && [-1, 0, 1].includes(b)) e.turn(m.id, a, b);
      if (cmd === "dash") e.dash(m.id);
      if (cmd === "pick" && [0, 1, 2].includes(a)) e.pick(m.id, a);
    }
    this.dirty = true;
  }
  remove(m) {
    if (!this.clients.delete(m)) return;
    if (m.id !== null) this.engine.leave(m.id);
    this.dirty = true;
    if (m.host) this.hostLeft = Date.now();
    if (!this.clients.size) {
      this.hostLeft = Date.now();
      this.advertise(false);
    }
  }
  run() {
    const now = Date.now();
    for (const m of this.clients) {
      if (now - m.last > 20000) {
        this.remove(m);
        end(m.ws, "Tilkoblingen ble brutt");
      }
    }
    if (![...this.clients].some((c) => c.host) && now - this.hostLeft > 30000) {
      const next = this.clients.values().next().value;
      if (!next) {
        clearInterval(this.timer);
        this.engine = null;
        return;
      }
      this.host = next.token;
      this.screen = false;
      next.host = true;
      next.ws.send(JSON.stringify({ id: next.id, host: true, code: this.code }));
      this.dirty = true;
    }
    if (this.clients.size && now - this.adTime > 7000) this.advertise(true);
    if (!this.active && !this.dirty) return;
    const e = this.engine;
    this.active = e.tick(this.active ? Math.max(0.001, Math.min(0.1, (now - this.last) / 1000)) : 0);
    this.last = now;
    this.dirty = false;
    const frame = new Uint8Array(e.memory.buffer, e.output_ptr(), e.snapshot_len());
    for (const m of this.clients) {
      try {
        if (!(m.ws.bufferedAmount > 65536)) m.ws.send(frame);
      } catch {
        this.remove(m);
      }
    }
  }
}
